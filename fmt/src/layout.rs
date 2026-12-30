//! The printer: a parsed template to formatted text.
//!
//! Every node has two layouts. The flat layout ([`Flat`]) puts the node on one line and
//! fails if the node holds a comment, a multi-line literal or fragment, or a construct
//! that is never inline. The broken layout ([`Printer`]) decides per node, at the column
//! where it is printed, whether the flat layout fits; otherwise it breaks the node by the
//! policy in <https://balduinlandolt.github.io/locksley/reference/formatting.html>.
//!
//! Convention: a print function never prints the trivia before its first token itself.
//! It gets a [`Sep`] for that position instead: [`Sep::Lead`] when the caller has already
//! handled it (block children, whose comments the block places), or the separator to
//! use, in which case comments in that trivia are placed inline.

use std::ops::Range;

use locksley_syntax::{
    ast::{
        Attribute, AttributeType, Block, ControlFlow, ControlFlowKind, Element, ElementBody,
        ElementId, HtmlName, HtmlNameFragment, HtmlNameOrMarkup, HtmlNamePunct, IdFragment, IdHole,
        IdName, IdRefItem, IdRefValue, IfExpr, IfOrBlock, JsMacro, Markup, MatchExpr, NoElement,
        Rust, Template, Toggler,
    },
    js::{
        JsBackendOption, JsBackendValue, JsBinOp, JsBlock, JsBraced, JsCallArgs, JsData, JsElse,
        JsExpr, JsField, JsFieldName, JsFilterPart, JsFilterValue, JsIf, JsObject, JsSignal,
        JsSignalList, JsSignalTarget, JsStmt, JsValues,
    },
};
use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;

use crate::{
    comments::{has_blank_line, has_comment, is_blank, scan},
    reindent::reindent,
};

/// Spaces per indentation level.
const INDENT: &str = "    ";

/// The widest `@if .. @else ..` kept on one line, `@` included (rustfmt's
/// `single_line_if_else_max_width`).
const SINGLE_LINE_IF_ELSE_WIDTH: usize = 50;

/// A node the printer does not handle (it only appears in templates with syntax errors,
/// which are never formatted).
#[derive(Debug)]
pub(crate) struct Unsupported(pub &'static str);

type Result<T = ()> = std::result::Result<T, Unsupported>;

/// Where a template sits in its file.
pub(crate) struct Context<'a> {
    /// The whole file.
    pub file: &'a str,
    /// Byte offset of the body (just after the `{`) in `file`.
    pub body_start: usize,
    /// The leading whitespace of the line that holds the `{`.
    pub base_indent: &'a str,
    /// Column (in chars) of the `{`.
    pub open_column: usize,
    /// Number of chars after the `}` on its line.
    pub rest_of_line: usize,
    /// The body spans several lines in the source.
    pub multi_line: bool,
    pub max_width: usize,
}

/// Formats a template; returns the text from `{` to `}` inclusive.
pub(crate) fn template(template: &Template, cx: &Context<'_>) -> Result<String> {
    let markups = &template.markups.markups;
    if markups.is_empty() && !has_comment(&template.trailing) {
        return Ok("{}".to_owned());
    }
    if !cx.multi_line {
        // `first: false`: the whitespace after the macro's `{` is checked too.
        let mut flat = Flat {
            text: Code::default(),
            first: false,
            ok: true,
        };
        flat_top(&mut flat, markups);
        flat.tok(&template.trailing, "}", Sep::Space);
        if flat.ok {
            let line = format!("{{{}", &*flat.text);
            if cx.open_column + width(&line) + cx.rest_of_line <= cx.max_width {
                return Ok(line);
            }
        }
    }
    let mut printer = Printer {
        out: Code::default(),
        cx,
    };
    printer.push("{");
    let inner = deeper(cx.base_indent);
    printer.children(markups, &template.trailing, &inner, cx.base_indent)?;
    Ok(printer.out.text)
}

/// The separator before a node's first token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sep {
    /// The caller has placed the trivia before the first token (and the line break).
    Lead,
    /// No space.
    Tight,
    /// One space.
    Space,
}

fn deeper(indent: &str) -> String {
    format!("{indent}{INDENT}")
}

fn width(text: &str) -> usize {
    text.chars().count()
}

/// Rust source under construction. Text is appended with a space only where gluing it
/// could lex differently in Rust 2024.
#[derive(Default)]
struct Code {
    text: String,
    /// `text` ends with a `.` token directly after an integer: whether the two lex as a
    /// float depends on what follows.
    dot_after_integer: bool,
}

impl Code {
    /// Appends `text`, with a space first where gluing would lex differently: an identifier
    /// or number followed by another word, a quote or `#` (one token, a literal suffix, or
    /// a reserved prefix such as `section#id`), `#` followed by `"` or `#` (a reserved
    /// guarded string), a literal followed by a word (a suffix), `.` followed by `.` (a
    /// range), or an integer followed by a `.` that would make it a float (see
    /// [`dot_makes_float`]).
    fn push(&mut self, text: &str) {
        let Some(next) = text.chars().next() else {
            return;
        };
        self.settle_dot(next);
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let clash = self.text.chars().next_back().is_some_and(|prev| {
            (word(prev) && (word(next) || matches!(next, '#' | '"' | '\'')))
                || (prev == '#' && matches!(next, '"' | '#'))
                || (matches!(prev, '"' | '\'') && word(next))
                || (prev == '.' && next == '.')
        });
        let dot = text
            .strip_prefix('.')
            .filter(|_| ends_with_integer(&self.text));
        if clash || dot.is_some_and(|rest| rest.chars().next().is_some_and(dot_makes_float)) {
            self.text.push(' ');
        }
        self.text.push_str(text);
        self.dot_after_integer = dot == Some("");
    }

    /// Ends the line (and leaves a blank one if `blank`) and starts the next at `indent`.
    fn newline(&mut self, indent: &str, blank: bool) {
        self.settle_dot('\n');
        let trimmed = self.text.trim_end_matches([' ', '\t']).len();
        self.text.truncate(trimmed);
        self.text.push_str(if blank { "\n\n" } else { "\n" });
        self.text.push_str(indent);
    }

    /// Moves a final `.` away from the integer before it if `next` would make them a float.
    fn settle_dot(&mut self, next: char) {
        if std::mem::take(&mut self.dot_after_integer) && dot_makes_float(next) {
            self.text.pop();
            self.text.push_str(" .");
        }
    }
}

impl std::ops::Deref for Code {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

/// Whether an integer, `.` and `next` lex as a float: `2.5`, but also `2.` before a
/// parenthesis, a quote, whitespace or a comment. Only a name (`2.on`) or another `.` keeps
/// the integer apart.
fn dot_makes_float(next: char) -> bool {
    !(next.is_alphabetic() || matches!(next, '_' | '.'))
}

/// Whether `text` ends with an integer without a suffix: `mt-2`, but not `h2` or `2px`.
/// The digits after the `.` of a float count too, which costs at most a space.
fn ends_with_integer(text: &str) -> bool {
    let word = text
        .rsplit(|c: char| !(c.is_alphanumeric() || c == '_'))
        .next()
        .unwrap_or_default();
    // rustc also reads `0x1.` as a float, and rejects it.
    let (digits, radix) = match word.get(..2) {
        Some("0x") => (&word[2..], 16),
        Some("0o" | "0b") => (&word[2..], 10),
        _ => (word, 10),
    };
    word.starts_with(|c: char| c.is_ascii_digit())
        && digits.chars().all(|c| c == '_' || c.is_digit(radix))
}

fn token_text(tokens: &impl ToTokens) -> String {
    tokens.to_token_stream().to_string()
}

// ---------------------------------------------------------------------------------------
// Leading trivia

/// The trivia before the first token of a markup.
fn markup_lead<E: Elem>(markup: &Markup<E>) -> &str {
    match markup {
        Markup::Block(block) => &block.brace.open_trivia,
        Markup::Lit(lit) => &lit.lit.trivia,
        Markup::Splice { paren, .. } => &paren.open_trivia,
        Markup::Element(element) => element.lead(),
        Markup::ControlFlow(control_flow) => &control_flow.at.trivia,
        Markup::Semi(semi) => &semi.trivia,
        Markup::Error(error) => &error.trivia,
        Markup::StrayKeyword { keyword, .. } => &keyword.trivia,
    }
}

fn name_lead(name: &HtmlName) -> Option<&str> {
    let pair = name.name.pairs().next()?;
    match pair.value() {
        HtmlNameFragment::Ident(ident) => Some(&ident.trivia),
        HtmlNameFragment::LitInt(lit) => Some(&lit.trivia),
        HtmlNameFragment::LitStr(lit) => Some(&lit.trivia),
        HtmlNameFragment::Empty => pair.punct().map(|punct| match punct {
            HtmlNamePunct::Colon(colon) => colon.trivia.as_str(),
            HtmlNamePunct::Hyphen(hyphen) => hyphen.trivia.as_str(),
            HtmlNamePunct::Dot(dot) => dot.trivia.as_str(),
        }),
    }
}

fn attr_lead(attr: &Attribute) -> &str {
    match attr {
        Attribute::Class { dot, .. } => &dot.trivia,
        Attribute::Id { pound, .. } => &pound.trivia,
        Attribute::Named { name, .. } => name_lead(name).unwrap_or_default(),
    }
}

fn body_lead(body: &ElementBody) -> &str {
    match body {
        ElementBody::Void(semi) => &semi.trivia,
        ElementBody::VoidSlash(slash) => &slash.trivia,
        ElementBody::Block(block) => &block.brace.open_trivia,
    }
}

/// A `;` child without a comment before it attaches to the previous child (`"one";`).
fn attaches<E: Elem>(markup: &Markup<E>) -> bool {
    matches!(markup, Markup::Semi(semi) if !has_comment(&semi.trivia))
}

fn is_class_or_id(attr: &Attribute) -> bool {
    matches!(attr, Attribute::Class { .. } | Attribute::Id { .. })
}

/// What the printer needs from the element type of a context ([`Element`] in element
/// bodies, [`NoElement`] in attribute values).
pub(crate) trait Elem: Sized {
    /// True in attribute values (where control flow sits inside a head).
    const IN_ATTRIBUTE: bool;
    fn lead(&self) -> &str;
    /// The element has a body block with at least one child.
    fn has_children(&self) -> bool;
    fn flat(&self, flat: &mut Flat, sep: Sep);
    fn print(&self, printer: &mut Printer<'_>, sep: Sep, indent: &str, trail: usize) -> Result;
}

impl Elem for NoElement {
    const IN_ATTRIBUTE: bool = true;
    fn lead(&self) -> &str {
        match *self {}
    }
    fn has_children(&self) -> bool {
        match *self {}
    }
    fn flat(&self, _flat: &mut Flat, _sep: Sep) {
        match *self {}
    }
    fn print(&self, _: &mut Printer<'_>, _: Sep, _: &str, _: usize) -> Result {
        match *self {}
    }
}

impl Elem for Element {
    const IN_ATTRIBUTE: bool = false;
    fn lead(&self) -> &str {
        if let Some(lead) = self.name.as_ref().and_then(name_lead) {
            return lead;
        }
        match self.attrs.first() {
            Some(attr) => attr_lead(attr),
            None => body_lead(&self.body),
        }
    }

    fn has_children(&self) -> bool {
        matches!(&self.body, ElementBody::Block(block) if !block.markups.markups.is_empty())
    }

    fn flat(&self, flat: &mut Flat, sep: Sep) {
        flat_head(flat, self, sep);
        match &self.body {
            ElementBody::Void(semi) => flat.tok(&semi.trivia, ";", Sep::Tight),
            ElementBody::VoidSlash(_) => flat.fail(),
            ElementBody::Block(block) => flat_block(flat, block, Sep::Space),
        }
    }

    fn print(&self, printer: &mut Printer<'_>, sep: Sep, indent: &str, trail: usize) -> Result {
        let cont = deeper(indent);
        printer.lead(self.lead(), sep, &cont);

        let mut whole = Flat::new();
        self.flat(&mut whole, Sep::Lead);
        if whole.ok && printer.fits(width(&whole.text) + trail) {
            printer.push(&whole.text);
            return Ok(());
        }

        let mut head = Flat::new();
        flat_head(&mut head, self, Sep::Lead);
        if head.ok && !has_comment(body_lead(&self.body)) {
            let head_width = width(&head.text);
            let keep = !wrapping_helps(self, &cont, trail, printer.cx.max_width);
            match &self.body {
                ElementBody::Void(_) if keep || printer.fits(head_width + 1 + trail) => {
                    printer.push(&head.text);
                    printer.push(";");
                    return Ok(());
                }
                ElementBody::Block(block) if keep && is_empty_block(block) => {
                    printer.push(&head.text);
                    printer.push(" {}");
                    return Ok(());
                }
                ElementBody::Block(block)
                    if !is_empty_block(block) && (keep || printer.fits(head_width + 2)) =>
                {
                    printer.push(&head.text);
                    printer.push(" {");
                    return printer.children(
                        &block.markups.markups,
                        &block.brace.close_trivia,
                        &cont,
                        indent,
                    );
                }
                _ => {}
            }
        }
        if !has_comment(body_lead(&self.body))
            && let Some(overflow) = Overflow::new(self)
            && printer.overflowing_element(self, &overflow, indent, trail)?
        {
            return Ok(());
        }
        printer.wrapped_element(self, indent)
    }
}

/// A head that stays on one line although its last value, a splice or a string, spans lines.
struct Overflow<'a> {
    before: Code,
    value: &'a Markup<NoElement>,
    first_line_width: usize,
}

impl<'a> Overflow<'a> {
    fn new(element: &'a Element) -> Option<Self> {
        let (last, others) = element.attrs.split_last()?;
        let Attribute::Named {
            name,
            question,
            attr_type: AttributeType::Normal { eq, value },
        } = last
        else {
            return None;
        };

        let mut flat = Flat::new();
        if let Some(name) = &element.name {
            flat_name(&mut flat, name, Sep::Lead);
        }
        let seps = attr_seps(element, Sep::Lead);
        for (attr, sep) in others.iter().zip(&seps) {
            flat_attr(&mut flat, attr, *sep);
        }
        flat_name(&mut flat, name, *seps.last()?);
        if let Some(question) = question {
            flat.tok(&question.trivia, "?", Sep::Tight);
        }
        flat.tok(&eq.trivia, "=", Sep::Tight);

        let (comment, text) = match value {
            Markup::Lit(lit) => (has_comment(&lit.lit.trivia), token_text(&lit.lit.node)),
            Markup::Splice { paren, expr } => (
                has_comment(&paren.open_trivia)
                    || has_comment(&expr.trivia)
                    || has_comment(&paren.close_trivia),
                format!("({}", expr.text.as_deref()?),
            ),
            _ => return None,
        };
        let (first, _) = text.split_once('\n')?;
        (flat.ok && !comment).then(|| Self {
            first_line_width: width(&flat.text) + width(first),
            before: flat.text,
            value,
        })
    }
}

/// False when wrapping the (flat) head of `element` could not help: it has a single
/// attribute to move, and that attribute's line would overflow anyway
/// (`path d="<long>" {}` stays on one line). A list of ids is measured by its first line
/// (`attr=(`), since wrapping breaks the list.
fn wrapping_helps(element: &Element, cont: &str, trail: usize, max_width: usize) -> bool {
    // The leading classes and ids stay on the first line (as in `wrapped_element`); the
    // attributes after them are what wrapping moves.
    let run = element
        .attrs
        .iter()
        .take_while(|attr| is_class_or_id(attr))
        .count();
    let mut movable = element.attrs.iter().skip(run);
    let (Some(attr), None) = (movable.next(), movable.next()) else {
        return true;
    };
    // A `js!` value expands on its own lines once its attribute is on a line of its own.
    if matches!(
        attr,
        Attribute::Named {
            attr_type: AttributeType::Js { .. },
            ..
        }
    ) {
        return true;
    }
    let id_list = matches!(
        attr,
        Attribute::Named {
            attr_type: AttributeType::IdRefList { .. },
            ..
        }
    );
    let mut flat = Flat::new();
    flat_attr_head(&mut flat, attr, Sep::Lead, true);
    let end = match &element.body {
        _ if id_list => 0,
        ElementBody::Block(block) if is_empty_block(block) => 3,
        ElementBody::Block(_) => 0,
        ElementBody::Void(_) | ElementBody::VoidSlash(_) => 1 + trail,
    };
    width(cont) + width(&flat.text) + end <= max_width
}

fn is_empty_block<E>(block: &Block<E>) -> bool {
    block.markups.markups.is_empty() && !has_comment(&block.brace.close_trivia)
}

// ---------------------------------------------------------------------------------------
// Flat layout

/// The flat (one-line) layout of a node, or a failure.
pub(crate) struct Flat {
    text: Code,
    /// No token printed yet: the next token's trivia is the caller's and no separator is
    /// printed before it.
    first: bool,
    ok: bool,
}

impl Flat {
    fn new() -> Self {
        Self {
            text: Code::default(),
            first: true,
            ok: true,
        }
    }

    fn fail(&mut self) {
        self.ok = false;
    }

    fn tok(&mut self, trivia: &str, text: &str, sep: Sep) {
        if !self.ok {
            return;
        }
        if (!self.first && has_comment(trivia)) || text.contains('\n') {
            self.ok = false;
            return;
        }
        if !self.first && sep == Sep::Space {
            self.text.push(" ");
        }
        self.first = false;
        self.text.push(text);
    }

    fn rust<T>(&mut self, rust: &Rust<T>, sep: Sep) {
        match &rust.text {
            Some(text) => self.tok(&rust.trivia, text, sep),
            None => self.fail(),
        }
    }
}

fn flat_markup<E: Elem>(flat: &mut Flat, markup: &Markup<E>, sep: Sep) {
    match markup {
        Markup::Lit(lit) => flat.tok(&lit.lit.trivia, &token_text(&lit.lit.node), sep),
        Markup::Splice { paren, expr } => {
            flat.tok(&paren.open_trivia, "(", sep);
            flat.rust(expr, Sep::Tight);
            flat.tok(&paren.close_trivia, ")", Sep::Tight);
        }
        Markup::Block(block) => flat_block(flat, block, sep),
        Markup::Element(element) => element.flat(flat, sep),
        Markup::ControlFlow(control_flow) => flat_control(flat, control_flow, sep),
        Markup::Semi(semi) => flat.tok(&semi.trivia, ";", sep),
        Markup::Error(_) | Markup::StrayKeyword { .. } => flat.fail(),
    }
}

/// The children of a collapsed block, each preceded by a space: only inline children and
/// no blank lines between them. Inline means: no control flow, and an element with a
/// non-empty body only as the block's only child (`li { a { "x" } }` collapses,
/// `tr { td { "a" } td { "b" } }` does not).
///
/// A piece that follows a piece on a new line in the source (an author's break in a text
/// run) fails too: collapsing would remove the break.
fn flat_children<E: Elem>(flat: &mut Flat, markups: &[Markup<E>]) {
    for (index, markup) in markups.iter().enumerate() {
        let nested_body = markups.len() > 1
            && matches!(markup, Markup::Element(element) if element.has_children());
        if matches!(markup, Markup::ControlFlow(_))
            || nested_body
            || (index > 0 && !attaches(markup) && has_blank_line(markup_lead(markup)))
            || (markup_lead(markup).contains('\n') && follows_piece(markups, index).is_some())
        {
            flat.fail();
        }
        let sep = if index > 0 && attaches(markup) {
            Sep::Tight
        } else {
            Sep::Space
        };
        flat_markup(flat, markup, sep);
    }
}

/// The flat text of a text-run piece: a literal or a splice whose flat form
/// succeeds (one line, no comment inside the parens). `None` for anything else.
fn piece<E: Elem>(markup: &Markup<E>) -> Option<String> {
    if !matches!(markup, Markup::Lit(_) | Markup::Splice { .. }) {
        return None;
    }
    let mut flat = Flat::new();
    flat_markup(&mut flat, markup, Sep::Lead);
    flat.ok.then_some(flat.text.text)
}

/// The flat text of `markups[index]` if it and the child before it are both pieces.
fn follows_piece<E: Elem>(markups: &[Markup<E>], index: usize) -> Option<String> {
    piece(markups.get(index.checked_sub(1)?)?)?;
    piece(markups.get(index)?)
}

/// The top level of a one-line template: like [`flat_children`], but control flow and
/// several elements with bodies may stay on the line (the template keeps its shape).
fn flat_top<E: Elem>(flat: &mut Flat, markups: &[Markup<E>]) {
    for (index, markup) in markups.iter().enumerate() {
        if index > 0 && !attaches(markup) && has_blank_line(markup_lead(markup)) {
            flat.fail();
        }
        let sep = if index > 0 && attaches(markup) {
            Sep::Tight
        } else {
            Sep::Space
        };
        flat_markup(flat, markup, sep);
    }
}

fn flat_block<E: Elem>(flat: &mut Flat, block: &Block<E>, sep: Sep) {
    flat.tok(&block.brace.open_trivia, "{", sep);
    flat_children(flat, &block.markups.markups);
    let close_sep = if block.markups.markups.is_empty() {
        Sep::Tight
    } else {
        Sep::Space
    };
    flat.tok(&block.brace.close_trivia, "}", close_sep);
}

/// A part of a name: a fragment, or a hole of an id family.
enum NamePart<'a> {
    Fragment(&'a HtmlNameFragment),
    Hole(&'a IdHole),
}

/// Where the tokens of a name go: the flat layout or the printer.
trait NameSink {
    fn tok(&mut self, trivia: &str, text: &str, sep: Sep);
    fn hole(&mut self, hole: &IdHole, sep: Sep) -> Result;
}

impl NameSink for Flat {
    fn tok(&mut self, trivia: &str, text: &str, sep: Sep) {
        Flat::tok(self, trivia, text, sep);
    }

    fn hole(&mut self, hole: &IdHole, sep: Sep) -> Result {
        flat_id_hole(self, hole, sep);
        Ok(())
    }
}

/// The printer with the indent for line breaks that comments need.
struct PrinterNameSink<'p, 'a, 'c> {
    printer: &'p mut Printer<'a>,
    cont: &'c str,
}

impl NameSink for PrinterNameSink<'_, '_, '_> {
    fn tok(&mut self, trivia: &str, text: &str, sep: Sep) {
        self.printer.tok(trivia, text, sep, self.cont);
    }

    fn hole(&mut self, hole: &IdHole, sep: Sep) -> Result {
        self.tok(&hole.paren.open_trivia, "(", sep);
        if let Some(expr) = &hole.expr {
            self.printer.rust(expr, Sep::Tight, self.cont)?;
        }
        self.tok(&hole.paren.close_trivia, ")", Sep::Tight);
        Ok(())
    }
}

/// The parts of a name with the separator after each, glued: `a-b`, `task-(id)`. A part
/// that is no token (an empty fragment) does not change the separator.
///
/// A space before a `.` stays, as one space.
fn emit_name<'a>(
    sink: &mut impl NameSink,
    parts: impl Iterator<Item = (NamePart<'a>, Option<&'a HtmlNamePunct>)>,
    sep: Sep,
) -> Result {
    let mut sep = sep;
    for (part, punct) in parts {
        match part {
            NamePart::Fragment(HtmlNameFragment::Ident(ident)) => {
                sink.tok(&ident.trivia, &ident.token.to_string(), sep);
            }
            NamePart::Fragment(HtmlNameFragment::LitInt(lit)) => {
                sink.tok(&lit.trivia, &token_text(&lit.token), sep);
            }
            NamePart::Fragment(HtmlNameFragment::LitStr(lit)) => {
                sink.tok(&lit.trivia, &token_text(&lit.token), sep);
            }
            NamePart::Fragment(HtmlNameFragment::Empty) => {}
            NamePart::Hole(hole) => sink.hole(hole, sep)?,
        }
        if !matches!(part, NamePart::Fragment(HtmlNameFragment::Empty)) {
            sep = Sep::Tight;
        }
        match punct {
            Some(HtmlNamePunct::Colon(colon)) => sink.tok(&colon.trivia, ":", sep),
            Some(HtmlNamePunct::Hyphen(hyphen)) => sink.tok(&hyphen.trivia, "-", sep),
            Some(HtmlNamePunct::Dot(dot)) => {
                let sep = if dot.trivia.is_empty() {
                    sep
                } else {
                    Sep::Space
                };
                sink.tok(&dot.trivia, ".", sep);
            }
            None => {}
        }
        sep = Sep::Tight;
    }
    Ok(())
}

/// The parts of an [`HtmlName`].
fn html_name_parts(
    name: &HtmlName,
) -> impl Iterator<Item = (NamePart<'_>, Option<&HtmlNamePunct>)> {
    name.name
        .pairs()
        .map(|pair| (NamePart::Fragment(pair.value()), pair.punct().copied()))
}

/// The parts of an [`IdName`].
fn id_name_parts(name: &IdName) -> impl Iterator<Item = (NamePart<'_>, Option<&HtmlNamePunct>)> {
    name.name.pairs().map(|pair| {
        let part = match pair.value() {
            IdFragment::Name(fragment) => NamePart::Fragment(fragment),
            IdFragment::Hole(hole) => NamePart::Hole(hole),
        };
        (part, pair.punct().copied())
    })
}

fn flat_name(flat: &mut Flat, name: &HtmlName, sep: Sep) {
    // A name without holes cannot fail.
    let _ = emit_name(flat, html_name_parts(name), sep);
}

/// An id name: like [`flat_name`], and a hole of a family (`task-(id)`) glued to its `-`
/// with its expression verbatim.
fn flat_id_name(flat: &mut Flat, name: &IdName, sep: Sep) {
    let _ = emit_name(flat, id_name_parts(name), sep);
}

fn flat_id_hole(flat: &mut Flat, hole: &IdHole, sep: Sep) {
    flat.tok(&hole.paren.open_trivia, "(", sep);
    if let Some(expr) = &hole.expr {
        flat.rust(expr, Sep::Tight);
    }
    flat.tok(&hole.paren.close_trivia, ")", Sep::Tight);
}

/// The value after a `#`: a name (or family) or a splice, glued to the `#`.
fn flat_id_ref_value(flat: &mut Flat, value: &IdRefValue) {
    match value {
        IdRefValue::Name(name) => flat_id_name(flat, name, Sep::Tight),
        IdRefValue::Splice { paren, expr } => {
            flat.tok(&paren.open_trivia, "(", Sep::Tight);
            flat.rust(expr, Sep::Tight);
            flat.tok(&paren.close_trivia, ")", Sep::Tight);
        }
    }
}

fn flat_element_id(flat: &mut Flat, id: &ElementId) {
    match id {
        ElementId::Value(value) => flat_id_ref_value(flat, value),
        ElementId::Markup(markup) => flat_markup(flat, markup, Sep::Tight),
    }
}

fn flat_name_or_markup(flat: &mut Flat, name: &HtmlNameOrMarkup, sep: Sep) {
    match name {
        HtmlNameOrMarkup::HtmlName(name) => flat_name(flat, name, sep),
        HtmlNameOrMarkup::Markup(markup) => flat_markup(flat, markup, sep),
    }
}

fn flat_toggler(flat: &mut Flat, toggler: &Toggler, sep: Sep) {
    flat.tok(&toggler.bracket.open_trivia, "[", sep);
    flat.rust(&toggler.cond, Sep::Tight);
    flat.tok(&toggler.bracket.close_trivia, "]", Sep::Tight);
}

fn flat_attr(flat: &mut Flat, attr: &Attribute, sep: Sep) {
    flat_attr_head(flat, attr, sep, false);
}

/// [`flat_attr`]; with `list_head`, a list of ids stops after its `(` (its first line in
/// a wrapped head).
fn flat_attr_head(flat: &mut Flat, attr: &Attribute, sep: Sep, list_head: bool) {
    match attr {
        Attribute::Class { dot, name, toggler } => {
            flat.tok(&dot.trivia, ".", sep);
            flat_name_or_markup(flat, name, Sep::Tight);
            if let Some(toggler) = toggler {
                flat_toggler(flat, toggler, Sep::Tight);
            }
        }
        Attribute::Id { pound, id } => {
            flat.tok(&pound.trivia, "#", sep);
            flat_element_id(flat, id);
        }
        Attribute::Named {
            name,
            question,
            attr_type,
        } => {
            flat_name(flat, name, sep);
            if let Some(question) = question {
                flat.tok(&question.trivia, "?", Sep::Tight);
            }
            match attr_type {
                AttributeType::Normal { eq, value } => {
                    flat.tok(&eq.trivia, "=", Sep::Tight);
                    flat_markup(flat, value, Sep::Tight);
                }
                AttributeType::Optional { eq, toggler } => {
                    flat.tok(&eq.trivia, "=", Sep::Tight);
                    flat_toggler(flat, toggler, Sep::Tight);
                }
                AttributeType::Empty(toggler) => {
                    if let Some(toggler) = toggler {
                        flat_toggler(flat, toggler, Sep::Tight);
                    }
                }
                AttributeType::IdRef { eq, item } => {
                    flat.tok(&eq.trivia, "=", Sep::Tight);
                    flat_id_ref_item(flat, item, Sep::Tight);
                }
                AttributeType::IdRefList { eq, paren, items } => {
                    flat.tok(&eq.trivia, "=", Sep::Tight);
                    flat.tok(&paren.open_trivia, "(", Sep::Tight);
                    if !list_head {
                        flat_id_ref_list_rest(flat, items, &paren.close_trivia);
                    }
                }
                AttributeType::Js { eq, js } => {
                    flat.tok(&eq.trivia, "=", Sep::Tight);
                    flat_js_macro(flat, js, Sep::Tight);
                }
                AttributeType::Signal { eq, dollar, name } => {
                    flat.tok(&eq.trivia, "=", Sep::Tight);
                    flat.tok(&dollar.trivia, "$", Sep::Tight);
                    flat.tok(&name.trivia, &name.token.to_string(), Sep::Tight);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// `js!`

/// Where `js!` tokens go: the flat layout or the printer.
trait Sink {
    fn tok(&mut self, trivia: &str, text: &str, sep: Sep) -> Result;
    fn rust<T: ToTokens>(&mut self, rust: &Rust<T>, sep: Sep) -> Result;
    fn id_item(&mut self, item: &IdRefItem, sep: Sep) -> Result;
    /// The route and the options of a backend action, and the `)`.
    fn backend_args<R: ToTokens>(
        &mut self,
        route: &Rust<R>,
        options: &[JsBackendOption],
        close_trivia: &str,
    ) -> Result;
    /// An object, after a space.
    fn object(&mut self, object: &JsObject) -> Result;
    /// A list of signals, after a space.
    fn signal_list(&mut self, list: &JsSignalList) -> Result;
    fn unsupported(&mut self, what: &'static str) -> Result;
}

impl Sink for Flat {
    fn tok(&mut self, trivia: &str, text: &str, sep: Sep) -> Result {
        Flat::tok(self, trivia, text, sep);
        Ok(())
    }

    fn rust<T: ToTokens>(&mut self, rust: &Rust<T>, sep: Sep) -> Result {
        Flat::rust(self, rust, sep);
        Ok(())
    }

    fn id_item(&mut self, item: &IdRefItem, sep: Sep) -> Result {
        flat_id_ref_item(self, item, sep);
        Ok(())
    }

    fn backend_args<R: ToTokens>(
        &mut self,
        route: &Rust<R>,
        options: &[JsBackendOption],
        close_trivia: &str,
    ) -> Result {
        js_backend_args(self, route, options, close_trivia)
    }

    fn object(&mut self, object: &JsObject) -> Result {
        js_object(self, object)
    }

    fn signal_list(&mut self, list: &JsSignalList) -> Result {
        js_signal_list(self, list)
    }

    fn unsupported(&mut self, _what: &'static str) -> Result {
        self.fail();
        Ok(())
    }
}

/// The printer with the indent for line breaks that comments need.
struct PrinterSink<'p, 'a> {
    printer: &'p mut Printer<'a>,
    cont: String,
    one_line: bool,
}

impl PrinterSink<'_, '_> {
    /// Prints with `print` if that gives one line that fits, else prints nothing and returns
    /// `false`. Inside another `one_line` it always prints: the outer one decides.
    fn one_line(&mut self, print: impl FnOnce(&mut Self) -> Result) -> Result<bool> {
        if self.one_line {
            print(self)?;
            return Ok(true);
        }
        let start = self.printer.out.text.len();
        self.one_line = true;
        let result = print(self);
        self.one_line = false;
        result?;
        // One more for the `,` or `;` after it.
        let fits = !self.printer.out[start..].contains('\n') && self.printer.fits(1);
        if !fits {
            self.printer.out.text.truncate(start);
            self.printer.out.dot_after_integer = false;
        }
        Ok(fits)
    }

    fn item_line(&mut self, trivia: &str) {
        self.printer.gap(trivia, &self.cont, &mut false, false);
        self.printer.newline(&self.cont, false);
    }

    fn at(&mut self, cont: String, print: impl FnOnce(&mut Self) -> Result) -> Result {
        let outer = std::mem::replace(&mut self.cont, cont);
        let result = print(self);
        self.cont = outer;
        result
    }
}

impl Sink for PrinterSink<'_, '_> {
    fn tok(&mut self, trivia: &str, text: &str, sep: Sep) -> Result {
        self.printer.tok(trivia, text, sep, &self.cont);
        Ok(())
    }

    fn rust<T: ToTokens>(&mut self, rust: &Rust<T>, sep: Sep) -> Result {
        self.printer.rust(rust, sep, &self.cont)
    }

    fn id_item(&mut self, item: &IdRefItem, sep: Sep) -> Result {
        self.printer.id_ref_item(item, sep, &self.cont)
    }

    fn backend_args<R: ToTokens>(
        &mut self,
        route: &Rust<R>,
        options: &[JsBackendOption],
        close_trivia: &str,
    ) -> Result {
        if options.is_empty() {
            return js_backend_args(self, route, options, close_trivia);
        }
        if self.one_line(|sink| js_backend_args(sink, route, options, close_trivia))? {
            return Ok(());
        }
        self.item_line(&route.trivia);
        self.rust(route, Sep::Lead)?;
        for option in options {
            self.tok(&option.comma.trivia, ",", Sep::Tight)?;
            self.item_line(&option.key.trivia);
            js_backend_option(self, option, Sep::Lead)?;
        }
        self.printer
            .gap(close_trivia, &self.cont, &mut false, false);
        // One level up, on the indent of the line with the `@`.
        let outer = self.cont.strip_suffix(INDENT).unwrap_or(&self.cont);
        self.printer.newline(outer, false);
        self.tok("", ")", Sep::Lead)
    }

    fn object(&mut self, object: &JsObject) -> Result {
        if object.fields.is_empty() && !has_comment(&object.brace.close_trivia) {
            return js_object(self, object);
        }
        if self.one_line(|sink| js_object(sink, object))? {
            return Ok(());
        }
        self.tok(&object.brace.open_trivia, "{", Sep::Space)?;
        self.at(deeper(&self.cont), |sink| {
            for pair in object.fields.pairs() {
                let field = pair.value();
                sink.item_line(match &field.name {
                    JsFieldName::Ident(name) => &name.trivia,
                    JsFieldName::Str(name) => &name.trivia,
                });
                js_field(sink, field, Sep::Lead)?;
                if let Some(comma) = pair.punct() {
                    sink.tok(&comma.trivia, ",", Sep::Tight)?;
                }
            }
            sink.printer
                .gap(&object.brace.close_trivia, &sink.cont, &mut false, false);
            Ok(())
        })?;
        self.item_line("");
        self.tok("", "}", Sep::Lead)
    }

    fn signal_list(&mut self, list: &JsSignalList) -> Result {
        if list.signals.is_empty() && !has_comment(&list.bracket.close_trivia) {
            return js_signal_list(self, list);
        }
        if self.one_line(|sink| js_signal_list(sink, list))? {
            return Ok(());
        }
        self.tok(&list.bracket.open_trivia, "[", Sep::Space)?;
        self.at(deeper(&self.cont), |sink| {
            for pair in list.signals.pairs() {
                sink.item_line(&pair.value().dollar.trivia);
                js_signal(sink, pair.value(), Sep::Lead)?;
                if let Some(comma) = pair.punct() {
                    sink.tok(&comma.trivia, ",", Sep::Tight)?;
                }
            }
            sink.printer
                .gap(&list.bracket.close_trivia, &sink.cont, &mut false, false);
            Ok(())
        })?;
        self.item_line("");
        self.tok("", "]", Sep::Lead)
    }

    fn unsupported(&mut self, what: &'static str) -> Result {
        Err(Unsupported(what))
    }
}

fn op_trivia(op: &JsBinOp) -> &str {
    match op {
        JsBinOp::Or(tok) => &tok.trivia,
        JsBinOp::And(tok) => &tok.trivia,
        JsBinOp::Eq(tok) => &tok.trivia,
        JsBinOp::Ne(tok) => &tok.trivia,
        JsBinOp::Lt(tok) => &tok.trivia,
        JsBinOp::Gt(tok) => &tok.trivia,
        JsBinOp::Le(tok) => &tok.trivia,
        JsBinOp::Ge(tok) => &tok.trivia,
    }
}

/// The trivia before the first token of a statement.
fn js_stmt_lead(stmt: &JsStmt) -> &str {
    match stmt {
        JsStmt::If(js_if) => &js_if.if_token.trivia,
        JsStmt::Assign { target, .. } => &target.dollar.trivia,
        JsStmt::Expr(expr) => js_expr_lead(expr),
        JsStmt::Filter(filter) => filter
            .parts
            .first()
            .map_or("", |part| part.key.trivia.as_str()),
        JsStmt::Error(error) => &error.trivia,
    }
}

fn js_expr_lead(expr: &JsExpr) -> &str {
    match expr {
        JsExpr::Ternary(ternary) => js_expr_lead(&ternary.cond),
        JsExpr::Binary(binary) => js_expr_lead(&binary.left),
        JsExpr::Not { bang, .. } => &bang.trivia,
        JsExpr::Member(member) => js_expr_lead(&member.receiver),
        JsExpr::Signal(signal) => &signal.dollar.trivia,
        JsExpr::Id(item) => &item.pound.trivia,
        JsExpr::Lit(lit) => &lit.trivia,
        JsExpr::Null(ident) | JsExpr::Object(ident) => &ident.trivia,
        JsExpr::Call(call) => &call.at.trivia,
        JsExpr::Splice { paren, .. } => &paren.open_trivia,
        JsExpr::Rust(rust) => &rust.trivia,
    }
}

fn js_expr<S: Sink>(sink: &mut S, expr: &JsExpr, sep: Sep) -> Result {
    match expr {
        JsExpr::Ternary(ternary) => {
            js_expr(sink, &ternary.cond, sep)?;
            sink.tok(&ternary.question.trivia, "?", Sep::Space)?;
            js_expr(sink, &ternary.then, Sep::Space)?;
            sink.tok(&ternary.colon.trivia, ":", Sep::Space)?;
            js_expr(sink, &ternary.otherwise, Sep::Space)
        }
        JsExpr::Binary(binary) => {
            js_expr(sink, &binary.left, sep)?;
            sink.tok(op_trivia(&binary.op), binary.op.as_str(), Sep::Space)?;
            js_expr(sink, &binary.right, Sep::Space)
        }
        JsExpr::Not { bang, expr } => {
            sink.tok(&bang.trivia, "!", sep)?;
            js_expr(sink, expr, Sep::Tight)
        }
        JsExpr::Member(member) => {
            js_expr(sink, &member.receiver, sep)?;
            sink.tok(&member.dot.trivia, ".", Sep::Tight)?;
            sink.tok(
                &member.name.trivia,
                &member.name.token.to_string(),
                Sep::Tight,
            )?;
            if let Some(args) = &member.args {
                sink.tok(&args.paren.open_trivia, "(", Sep::Tight)?;
                js_values(sink, &args.args)?;
                sink.tok(&args.paren.close_trivia, ")", Sep::Tight)?;
            }
            Ok(())
        }
        JsExpr::Signal(signal) => js_signal(sink, signal, sep),
        JsExpr::Id(item) => sink.id_item(item, sep),
        JsExpr::Lit(lit) => sink.tok(&lit.trivia, &token_text(&lit.token), sep),
        JsExpr::Null(ident) | JsExpr::Object(ident) => {
            sink.tok(&ident.trivia, &ident.token.to_string(), sep)
        }
        JsExpr::Call(call) => {
            sink.tok(&call.at.trivia, "@", sep)?;
            sink.tok(&call.name.trivia, &call.name.token.to_string(), Sep::Tight)?;
            sink.tok(&call.paren.open_trivia, "(", Sep::Tight)?;
            let close_trivia = &call.paren.close_trivia;
            match &call.args {
                JsCallArgs::Backend { route, options } => {
                    sink.backend_args(route, options, close_trivia)
                }
                JsCallArgs::Function(args) => {
                    js_values(sink, args)?;
                    sink.tok(close_trivia, ")", Sep::Tight)
                }
            }
        }
        JsExpr::Splice { paren, expr } => {
            sink.tok(&paren.open_trivia, "(", sep)?;
            sink.rust(expr, Sep::Tight)?;
            sink.tok(&paren.close_trivia, ")", Sep::Tight)
        }
        JsExpr::Rust(rust) => sink.rust(rust, sep),
    }
}

/// An object or a value, after a space.
fn js_data<S: Sink>(sink: &mut S, data: &JsData) -> Result {
    match data {
        JsData::Value(value) => js_expr(sink, value, Sep::Space),
        JsData::Object(object) => sink.object(object),
    }
}

fn js_backend_args<S: Sink, R: ToTokens>(
    sink: &mut S,
    route: &Rust<R>,
    options: &[JsBackendOption],
    close_trivia: &str,
) -> Result {
    sink.rust(route, Sep::Tight)?;
    for option in options {
        sink.tok(&option.comma.trivia, ",", Sep::Tight)?;
        js_backend_option(sink, option, Sep::Space)?;
    }
    sink.tok(close_trivia, ")", Sep::Tight)
}

fn js_backend_option<S: Sink>(sink: &mut S, option: &JsBackendOption, sep: Sep) -> Result {
    sink.tok(&option.key.trivia, &option.key.token.to_string(), sep)?;
    if let Some((eq, value)) = &option.value {
        sink.tok(&eq.trivia, "=", Sep::Space)?;
        match value {
            JsBackendValue::Data(data) => js_data(sink, data)?,
            JsBackendValue::Signals(list) => sink.signal_list(list)?,
        }
    }
    Ok(())
}

fn js_signal_list<S: Sink>(sink: &mut S, list: &JsSignalList) -> Result {
    sink.tok(&list.bracket.open_trivia, "[", Sep::Space)?;
    for (index, pair) in list.signals.pairs().enumerate() {
        let sep = if index == 0 { Sep::Tight } else { Sep::Space };
        js_signal(sink, pair.value(), sep)?;
        if let Some(comma) = pair.punct() {
            sink.tok(&comma.trivia, ",", Sep::Tight)?;
        }
    }
    sink.tok(&list.bracket.close_trivia, "]", Sep::Tight)
}

fn js_field<S: Sink>(sink: &mut S, field: &JsField, sep: Sep) -> Result {
    match &field.name {
        JsFieldName::Ident(name) => sink.tok(&name.trivia, &name.token.to_string(), sep)?,
        JsFieldName::Str(name) => sink.tok(&name.trivia, &token_text(&name.token), sep)?,
    }
    sink.tok(&field.colon.trivia, ":", Sep::Tight)?;
    js_data(sink, &field.value)
}

fn js_object<S: Sink>(sink: &mut S, object: &JsObject) -> Result {
    sink.tok(&object.brace.open_trivia, "{", Sep::Space)?;
    for pair in object.fields.pairs() {
        js_field(sink, pair.value(), Sep::Space)?;
        if let Some(comma) = pair.punct() {
            sink.tok(&comma.trivia, ",", Sep::Tight)?;
        }
    }
    let close_sep = if object.fields.is_empty() {
        Sep::Tight
    } else {
        Sep::Space
    };
    sink.tok(&object.brace.close_trivia, "}", close_sep)
}

/// Values separated by `, `.
fn js_values<S: Sink>(sink: &mut S, values: &JsValues) -> Result {
    for (index, pair) in values.pairs().enumerate() {
        let sep = if index == 0 { Sep::Tight } else { Sep::Space };
        js_expr(sink, pair.value(), sep)?;
        if let Some(comma) = pair.punct() {
            sink.tok(&comma.trivia, ",", Sep::Tight)?;
        }
    }
    Ok(())
}

fn js_signal<S: Sink>(sink: &mut S, signal: &JsSignal, sep: Sep) -> Result {
    sink.tok(&signal.dollar.trivia, "$", sep)?;
    match &signal.target {
        JsSignalTarget::Name(name) => sink.tok(&name.trivia, &name.token.to_string(), Sep::Tight),
        JsSignalTarget::Splice { paren, expr } => {
            sink.tok(&paren.open_trivia, "(", Sep::Tight)?;
            sink.rust(expr, Sep::Tight)?;
            sink.tok(&paren.close_trivia, ")", Sep::Tight)
        }
    }
}

fn js_filter_part<S: Sink>(sink: &mut S, part: &JsFilterPart, sep: Sep) -> Result {
    sink.tok(&part.key.trivia, &part.key.token.to_string(), sep)?;
    sink.tok(&part.eq.trivia, "=", Sep::Space)?;
    match &part.value {
        JsFilterValue::Signals(list) => sink.signal_list(list),
        JsFilterValue::Pattern(value) => js_expr(sink, value, Sep::Space),
    }
}

/// A statement on one line (a flat `if` included).
fn js_stmt<S: Sink>(sink: &mut S, stmt: &JsStmt, sep: Sep) -> Result {
    match stmt {
        JsStmt::If(js_if) => js_if_flat(sink, js_if, sep),
        JsStmt::Assign { target, eq, value } => {
            js_signal(sink, target, sep)?;
            sink.tok(&eq.trivia, "=", Sep::Space)?;
            js_expr(sink, value, Sep::Space)
        }
        JsStmt::Expr(expr) => js_expr(sink, expr, sep),
        JsStmt::Filter(filter) => {
            for (index, pair) in filter.parts.pairs().enumerate() {
                let sep = if index == 0 { sep } else { Sep::Space };
                js_filter_part(sink, pair.value(), sep)?;
                if let Some(comma) = pair.punct() {
                    sink.tok(&comma.trivia, ",", Sep::Tight)?;
                }
            }
            Ok(())
        }
        JsStmt::Error(_) => sink.unsupported("skipped input in `js!`"),
    }
}

fn js_if_flat<S: Sink>(sink: &mut S, js_if: &JsIf, sep: Sep) -> Result {
    sink.tok(&js_if.if_token.trivia, "if", sep)?;
    js_expr(sink, &js_if.cond, Sep::Space)?;
    js_braced_flat(sink, &js_if.then_branch, Sep::Space)?;
    if let Some((else_token, branch)) = &js_if.else_branch {
        sink.tok(&else_token.trivia, "else", Sep::Space)?;
        match &**branch {
            JsElse::If(js_if) => js_if_flat(sink, js_if, Sep::Space)?,
            JsElse::Block(braced) => js_braced_flat(sink, braced, Sep::Space)?,
        }
    }
    Ok(())
}

fn js_braced_flat<S: Sink>(sink: &mut S, braced: &JsBraced, sep: Sep) -> Result {
    sink.tok(&braced.brace.open_trivia, "{", sep)?;
    js_block_flat(sink, &braced.block, &braced.brace.close_trivia)
}

/// The statements after a `{` and the `}`.
fn js_block_flat<S: Sink>(sink: &mut S, block: &JsBlock, close_trivia: &str) -> Result {
    for item in &block.stmts {
        js_stmt(sink, &item.stmt, Sep::Space)?;
        if let Some(semi) = &item.semi {
            sink.tok(&semi.trivia, ";", Sep::Tight)?;
        }
    }
    let close_sep = if block.stmts.is_empty() {
        Sep::Tight
    } else {
        Sep::Space
    };
    sink.tok(close_trivia, "}", close_sep)
}

fn flat_js_macro(flat: &mut Flat, js: &JsMacro, sep: Sep) {
    flat.tok(&js.name.trivia, "js", sep);
    flat.tok(&js.bang.trivia, "!", Sep::Tight);
    flat.tok(&js.brace.open_trivia, "{", Sep::Tight);
    // A flat layout never fails with `Err`.
    let _ = js_block_flat(flat, &js.block, &js.brace.close_trivia);
}

/// The items of a list of ids after its `(`: the first glued to it, one space between
/// items, `)` glued to the last.
fn flat_id_ref_list_rest(flat: &mut Flat, items: &[IdRefItem], close_trivia: &str) {
    for (index, item) in items.iter().enumerate() {
        let sep = if index == 0 { Sep::Tight } else { Sep::Space };
        flat_id_ref_item(flat, item, sep);
    }
    flat.tok(close_trivia, ")", Sep::Tight);
}

/// One item of an id-reference value: `#` glued to its name or splice.
fn flat_id_ref_item(flat: &mut Flat, item: &IdRefItem, sep: Sep) {
    flat.tok(&item.pound.trivia, "#", sep);
    flat_id_ref_value(flat, &item.value);
}

/// The separators of an element's attributes: classes directly after the name (or at the
/// start of a nameless element) attach, and so do classes after an id; an id gets a space
/// (`div #main.wide`, `a.btn.on[active] #(id)`), and so does every attribute after the
/// first named one.
fn attr_seps(element: &Element, sep: Sep) -> Vec<Sep> {
    let mut attached = true;
    let mut started = element.name.is_some();
    element
        .attrs
        .iter()
        .map(|attr| {
            attached &= is_class_or_id(attr);
            let attr_sep = if !started {
                sep
            } else if attached && !matches!(attr, Attribute::Id { .. }) {
                Sep::Tight
            } else {
                Sep::Space
            };
            started = true;
            attr_sep
        })
        .collect()
}

fn flat_head(flat: &mut Flat, element: &Element, sep: Sep) {
    if let Some(name) = &element.name {
        flat_name(flat, name, sep);
    }
    for (attr, attr_sep) in element.attrs.iter().zip(attr_seps(element, sep)) {
        flat_attr(flat, attr, attr_sep);
    }
}

fn flat_control<E: Elem>(flat: &mut Flat, control_flow: &ControlFlow<E>, sep: Sep) {
    flat.tok(&control_flow.at.trivia, "@", sep);
    match &control_flow.kind {
        ControlFlowKind::Let(local) => flat.rust(local, Sep::Tight),
        ControlFlowKind::If(if_expr) => {
            let start = flat.text.len();
            flat_if(flat, if_expr, Sep::Tight);
            // In element bodies, an `@if` with `@else` is one line only if it is short
            // and has no `@else if` (rustfmt's `single_line_if_else_max_width`).
            if let Some((_, _, branch)) = &if_expr.else_branch
                && !E::IN_ATTRIBUTE
            {
                let chain = flat.text.get(start..).unwrap_or_default();
                if matches!(**branch, IfOrBlock::If(_))
                    || width(chain) + 1 > SINGLE_LINE_IF_ELSE_WIDTH
                {
                    flat.fail();
                }
            }
        }
        ControlFlowKind::For(for_expr) => {
            flat.tok(&for_expr.for_token.trivia, "for", Sep::Tight);
            flat.rust(&for_expr.pat, Sep::Space);
            flat.tok(&for_expr.in_token.trivia, "in", Sep::Space);
            flat.rust(&for_expr.expr, Sep::Space);
            flat_block(flat, &for_expr.body, Sep::Space);
        }
        ControlFlowKind::While(while_expr) => {
            flat.tok(&while_expr.while_token.trivia, "while", Sep::Tight);
            flat.rust(&while_expr.cond, Sep::Space);
            flat_block(flat, &while_expr.body, Sep::Space);
        }
        ControlFlowKind::Match(_) => flat.fail(),
    }
}

fn flat_if<E: Elem>(flat: &mut Flat, if_expr: &IfExpr<E>, sep: Sep) {
    flat.tok(&if_expr.if_token.trivia, "if", sep);
    flat.rust(&if_expr.cond, Sep::Space);
    flat_block(flat, &if_expr.then_branch, Sep::Space);
    if let Some((at, else_token, branch)) = &if_expr.else_branch {
        flat.tok(&at.trivia, "@", Sep::Space);
        flat.tok(&else_token.trivia, "else", Sep::Tight);
        match &**branch {
            IfOrBlock::If(if_expr) => flat_if(flat, if_expr, Sep::Space),
            IfOrBlock::Block(block) => flat_block(flat, block, Sep::Space),
        }
    }
}

// ---------------------------------------------------------------------------------------
// Broken layout

/// The broken layout: prints into `out` (which starts with the template's `{`).
pub(crate) struct Printer<'a> {
    out: Code,
    cx: &'a Context<'a>,
}

impl Printer<'_> {
    fn push(&mut self, text: &str) {
        self.out.push(text);
    }

    fn current_line(&self) -> Option<&str> {
        self.out.rfind('\n').map(|index| &self.out[index + 1..])
    }

    /// The column (in chars) where the next text goes.
    fn column(&self) -> usize {
        match self.current_line() {
            Some(line) => width(line),
            None => self.cx.open_column + width(&self.out),
        }
    }

    /// The indent (in chars) of the current line.
    fn line_indent(&self) -> usize {
        let line = self.current_line().unwrap_or(self.cx.base_indent);
        width(line) - width(line.trim_start_matches([' ', '\t']))
    }

    fn fits(&self, text_width: usize) -> bool {
        self.column() + text_width <= self.cx.max_width
    }

    fn at_line_start(&self) -> bool {
        self.current_line().is_some_and(is_blank)
    }

    fn line_count(&self) -> usize {
        self.out.matches('\n').count()
    }

    fn newline(&mut self, indent: &str, blank: bool) {
        self.out.newline(indent, blank);
    }

    /// Places the comments of trivia that is not between block children: each one
    /// separated by a space, or on a new line at `cont` where the source had a newline
    /// before it. After them comes a newline (after a `//` comment or where the source
    /// had one) or a space. Without comments only the separator is printed.
    fn trivia(&mut self, trivia: &str, space: bool, cont: &str) {
        let gap = scan(trivia);
        if gap.comments.is_empty() {
            if space {
                self.push(" ");
            }
            return;
        }
        for comment in &gap.comments {
            if comment.newline_before {
                self.newline(cont, false);
            } else if !self.at_line_start() {
                self.push(" ");
            }
            self.push(comment.text);
        }
        if gap.ends_line() {
            self.newline(cont, false);
        } else {
            self.push(" ");
        }
    }

    fn lead(&mut self, trivia: &str, sep: Sep, cont: &str) {
        match sep {
            Sep::Lead => {}
            Sep::Tight => self.trivia(trivia, false, cont),
            Sep::Space => self.trivia(trivia, true, cont),
        }
    }

    fn tok(&mut self, trivia: &str, text: &str, sep: Sep, cont: &str) {
        self.lead(trivia, sep, cont);
        self.push(text);
    }

    /// Places the comments between block children (or before a block's `}`): a comment
    /// that followed a token on the same line stays there, any other goes on its own line
    /// at `indent`. Returns whether a blank line goes before the next child. Blank lines
    /// are kept only where `blanks` is set and not directly after the `{` line.
    fn gap(&mut self, trivia: &str, indent: &str, at_start: &mut bool, blanks: bool) -> bool {
        let gap = scan(trivia);
        for comment in &gap.comments {
            // A block comment right after a `{` goes on its own line (`{ // note` stays).
            let after_open = self.out.ends_with('{') && !comment.is_line();
            if !comment.newline_before && !self.at_line_start() && !after_open {
                self.push(" ");
            } else {
                self.newline(indent, blanks && comment.blank_before && !*at_start);
                *at_start = false;
            }
            self.push(comment.text);
        }
        blanks && gap.blank_before_end && !*at_start
    }

    /// The children of an expanded block, after its `{`: each on its own line at `indent`,
    /// then `}` at `outer`. Text runs are the exception: a piece that followed a piece on
    /// the same source line (no comment, no newline between them) stays on the line after
    /// one space if it fits there; otherwise it starts a new line at `indent` like any
    /// other child.
    fn children<E: Elem>(
        &mut self,
        markups: &[Markup<E>],
        close_trivia: &str,
        indent: &str,
        outer: &str,
    ) -> Result {
        let mut at_start = true;
        for (index, markup) in markups.iter().enumerate() {
            if index > 0 && attaches(markup) {
                self.push(";");
                continue;
            }
            let lead = markup_lead(markup);
            if !lead.contains('\n')
                && !has_comment(lead)
                && let Some(text) = follows_piece(markups, index)
                && self.fits(1 + width(&text))
            {
                self.push(" ");
                self.push(&text);
                continue;
            }
            let blank = self.gap(lead, indent, &mut at_start, true);
            self.newline(indent, blank);
            at_start = false;
            self.markup(markup, Sep::Lead, indent, 0)?;
        }
        self.gap(close_trivia, indent, &mut at_start, true);
        self.newline(outer, false);
        self.push("}");
        Ok(())
    }

    /// Prints a markup at the current position. `indent` is the indent of the line it
    /// starts on (children of its blocks go one level deeper); `trail` is the width of
    /// what follows it on its line (a match arm's comma).
    fn markup<E: Elem>(
        &mut self,
        markup: &Markup<E>,
        sep: Sep,
        indent: &str,
        trail: usize,
    ) -> Result {
        let cont = deeper(indent);
        match markup {
            Markup::Lit(lit) => {
                self.tok(&lit.lit.trivia, &token_text(&lit.lit.node), sep, &cont);
            }
            Markup::Splice { paren, expr } => {
                self.tok(&paren.open_trivia, "(", sep, &cont);
                self.rust(expr, Sep::Tight, &cont)?;
                self.tok(&paren.close_trivia, ")", Sep::Tight, &cont);
            }
            Markup::Block(block) => self.block(block, sep, indent, trail)?,
            Markup::Element(element) => element.print(self, sep, indent, trail)?,
            Markup::ControlFlow(control_flow) => {
                self.control(control_flow, sep, indent, trail)?;
            }
            Markup::Semi(semi) => self.tok(&semi.trivia, ";", sep, &cont),
            Markup::Error(_) => return Err(Unsupported("skipped input")),
            Markup::StrayKeyword { .. } => return Err(Unsupported("keyword without `@`")),
        }
        Ok(())
    }

    /// A block by the block rule: collapsed if it can be and fits, else expanded.
    fn block<E: Elem>(&mut self, block: &Block<E>, sep: Sep, indent: &str, trail: usize) -> Result {
        let cont = deeper(indent);
        self.lead(&block.brace.open_trivia, sep, &cont);
        let mut flat = Flat::new();
        flat_block(&mut flat, block, Sep::Lead);
        if flat.ok && self.fits(width(&flat.text) + trail) {
            self.push(&flat.text);
            return Ok(());
        }
        self.push("{");
        self.children(
            &block.markups.markups,
            &block.brace.close_trivia,
            &cont,
            indent,
        )
    }

    /// The block of a control flow construct that is not flat: `{}` when empty, else
    /// expanded.
    fn expanded_block<E: Elem>(&mut self, block: &Block<E>, indent: &str) -> Result {
        let cont = deeper(indent);
        self.tok(&block.brace.open_trivia, "{", Sep::Space, &cont);
        if is_empty_block(block) {
            self.push("}");
            return Ok(());
        }
        self.children(
            &block.markups.markups,
            &block.brace.close_trivia,
            &cont,
            indent,
        )
    }

    /// A Rust fragment, verbatim; if it spans lines, its continuation lines move with the
    /// indent of the line it starts on.
    fn rust<T: ToTokens>(&mut self, rust: &Rust<T>, sep: Sep, cont: &str) -> Result {
        self.lead(&rust.trivia, sep, cont);
        let text = rust
            .text
            .as_deref()
            .ok_or(Unsupported("Rust fragment without source text"))?;
        if !text.contains('\n') {
            self.push(text);
            return Ok(());
        }
        let tokens = rust.node.to_token_stream();
        let Some(start) = first_byte(tokens.clone()) else {
            self.push(text);
            return Ok(());
        };
        let old = source_line_indent(self.cx.file, self.cx.body_start + start);
        let new = self.line_indent();
        let delta = new.cast_signed() - old.cast_signed();
        let mut literals = Vec::new();
        literal_ranges(tokens, &mut literals);
        let literals: Vec<Range<usize>> = literals
            .into_iter()
            .map(|range| range.start.saturating_sub(start)..range.end.saturating_sub(start))
            .collect();
        let moved = reindent(text, delta, &literals);
        self.push(&moved);
        Ok(())
    }

    fn name(&mut self, name: &HtmlName, sep: Sep, cont: &str) {
        // A name without holes cannot fail.
        let _ = emit_name(
            &mut PrinterNameSink {
                printer: self,
                cont,
            },
            html_name_parts(name),
            sep,
        );
    }

    /// An id name: like [`Self::name`], and a hole of a family glued to its `-` with its
    /// expression verbatim.
    fn id_name(&mut self, name: &IdName, sep: Sep, cont: &str) -> Result {
        emit_name(
            &mut PrinterNameSink {
                printer: self,
                cont,
            },
            id_name_parts(name),
            sep,
        )
    }

    /// The value after a `#`: a name (or family) or a splice, glued to the `#`.
    fn id_ref_value(&mut self, value: &IdRefValue, sep: Sep, cont: &str) -> Result {
        match value {
            IdRefValue::Name(name) => self.id_name(name, sep, cont),
            IdRefValue::Splice { paren, expr } => {
                self.tok(&paren.open_trivia, "(", sep, cont);
                self.rust(expr, Sep::Tight, cont)?;
                self.tok(&paren.close_trivia, ")", Sep::Tight, cont);
                Ok(())
            }
        }
    }

    fn name_or_markup(&mut self, name: &HtmlNameOrMarkup, sep: Sep, cont: &str) -> Result {
        match name {
            HtmlNameOrMarkup::HtmlName(name) => {
                self.name(name, sep, cont);
                Ok(())
            }
            HtmlNameOrMarkup::Markup(markup) => self.markup(markup, sep, cont, 0),
        }
    }

    fn toggler(&mut self, toggler: &Toggler, sep: Sep, cont: &str) -> Result {
        self.tok(&toggler.bracket.open_trivia, "[", sep, cont);
        self.rust(&toggler.cond, Sep::Tight, cont)?;
        self.tok(&toggler.bracket.close_trivia, "]", Sep::Tight, cont);
        Ok(())
    }

    /// An attribute in a wrapped head. `cont` is the indent of the head's continuation
    /// lines; a block value expands from there.
    fn attr(&mut self, attr: &Attribute, sep: Sep, cont: &str) -> Result {
        match attr {
            Attribute::Class { dot, name, toggler } => {
                self.tok(&dot.trivia, ".", sep, cont);
                self.name_or_markup(name, Sep::Tight, cont)?;
                if let Some(toggler) = toggler {
                    self.toggler(toggler, Sep::Tight, cont)?;
                }
            }
            Attribute::Id { pound, id } => {
                self.tok(&pound.trivia, "#", sep, cont);
                match id {
                    ElementId::Value(value) => self.id_ref_value(value, Sep::Tight, cont)?,
                    ElementId::Markup(markup) => self.markup(markup, Sep::Tight, cont, 0)?,
                }
            }
            Attribute::Named {
                name,
                question,
                attr_type,
            } => {
                self.name(name, sep, cont);
                if let Some(question) = question {
                    self.tok(&question.trivia, "?", Sep::Tight, cont);
                }
                match attr_type {
                    AttributeType::Normal { eq, value } => {
                        self.tok(&eq.trivia, "=", Sep::Tight, cont);
                        self.markup(value, Sep::Tight, cont, 0)?;
                    }
                    AttributeType::Optional { eq, toggler } => {
                        self.tok(&eq.trivia, "=", Sep::Tight, cont);
                        self.toggler(toggler, Sep::Tight, cont)?;
                    }
                    AttributeType::Empty(toggler) => {
                        if let Some(toggler) = toggler {
                            self.toggler(toggler, Sep::Tight, cont)?;
                        }
                    }
                    AttributeType::IdRef { eq, item } => {
                        self.tok(&eq.trivia, "=", Sep::Tight, cont);
                        self.id_ref_item(item, Sep::Tight, cont)?;
                    }
                    AttributeType::IdRefList { eq, paren, items } => {
                        self.tok(&eq.trivia, "=", Sep::Tight, cont);
                        self.tok(&paren.open_trivia, "(", Sep::Tight, cont);
                        self.id_ref_list(items, &paren.close_trivia, cont)?;
                    }
                    AttributeType::Js { eq, js } => {
                        self.tok(&eq.trivia, "=", Sep::Tight, cont);
                        self.js_macro(js, Sep::Tight, cont)?;
                    }
                    AttributeType::Signal { eq, dollar, name } => {
                        self.tok(&eq.trivia, "=", Sep::Tight, cont);
                        self.tok(&dollar.trivia, "$", Sep::Tight, cont);
                        self.tok(&name.trivia, &name.token.to_string(), Sep::Tight, cont);
                    }
                }
            }
        }
        Ok(())
    }

    /// `js!{ .. }` on the line indented by `cont`: flat if it fits there, else expanded
    /// with the statements one level deeper and `}` at `cont`.
    fn js_macro(&mut self, js: &JsMacro, sep: Sep, cont: &str) -> Result {
        self.tok(&js.name.trivia, "js", sep, cont);
        self.tok(&js.bang.trivia, "!", Sep::Tight, cont);
        self.lead(&js.brace.open_trivia, Sep::Tight, cont);
        let mut flat = Flat::new();
        flat.tok("", "{", Sep::Lead);
        let _ = js_block_flat(&mut flat, &js.block, &js.brace.close_trivia);
        if flat.ok && self.fits(width(&flat.text)) {
            self.push(&flat.text);
            return Ok(());
        }
        self.push("{");
        self.js_block(&js.block, &js.brace.close_trivia, &deeper(cont), cont)
    }

    /// The statements of an expanded `js!` block after its `{`: each on its own line at
    /// `indent` (with its `;`), then `}` at `outer`.
    fn js_block(
        &mut self,
        block: &JsBlock,
        close_trivia: &str,
        indent: &str,
        outer: &str,
    ) -> Result {
        let mut at_start = true;
        for item in &block.stmts {
            let blank = self.gap(js_stmt_lead(&item.stmt), indent, &mut at_start, true);
            self.newline(indent, blank);
            at_start = false;
            self.js_stmt(&item.stmt, indent)?;
            if let Some(semi) = &item.semi {
                self.tok(&semi.trivia, ";", Sep::Tight, &deeper(indent));
            }
        }
        self.gap(close_trivia, indent, &mut at_start, true);
        self.newline(outer, false);
        self.push("}");
        Ok(())
    }

    /// A statement at the start of a line indented by `indent`: flat if it fits, an `if`
    /// with its bodies expanded, or anything else on one line, which breaks only in the
    /// arguments of a backend action.
    fn js_stmt(&mut self, stmt: &JsStmt, indent: &str) -> Result {
        let mut flat = Flat::new();
        let _ = js_stmt(&mut flat, stmt, Sep::Lead);
        if flat.ok && self.fits(width(&flat.text)) {
            self.push(&flat.text);
            return Ok(());
        }
        match stmt {
            JsStmt::If(js_if) => self.js_if(js_if, indent),
            JsStmt::Filter(filter) => {
                let mut sink = PrinterSink {
                    printer: self,
                    cont: indent.to_owned(),
                    one_line: false,
                };
                for (index, pair) in filter.parts.pairs().enumerate() {
                    let part = pair.value();
                    if index > 0 {
                        sink.item_line(&part.key.trivia);
                    }
                    js_filter_part(&mut sink, part, Sep::Lead)?;
                    if let Some(comma) = pair.punct() {
                        sink.tok(&comma.trivia, ",", Sep::Tight)?;
                    }
                }
                Ok(())
            }
            stmt => {
                let mut sink = PrinterSink {
                    printer: self,
                    cont: deeper(indent),
                    one_line: false,
                };
                js_stmt(&mut sink, stmt, Sep::Lead)
            }
        }
    }

    /// An `if` with expanded bodies: `if cond {`, the statements one level deeper, then
    /// `} else {` (or `} else if cond {`) and `}` at `indent`.
    fn js_if(&mut self, js_if: &JsIf, indent: &str) -> Result {
        let cont = deeper(indent);
        self.tok(&js_if.if_token.trivia, "if", Sep::Lead, &cont);
        {
            let mut sink = PrinterSink {
                printer: self,
                cont: cont.clone(),
                one_line: false,
            };
            js_expr(&mut sink, &js_if.cond, Sep::Space)?;
        }
        let braced = &js_if.then_branch;
        self.tok(&braced.brace.open_trivia, "{", Sep::Space, &cont);
        self.js_block(&braced.block, &braced.brace.close_trivia, &cont, indent)?;
        if let Some((else_token, branch)) = &js_if.else_branch {
            self.tok(&else_token.trivia, "else", Sep::Space, &cont);
            match &**branch {
                JsElse::If(js_if) => {
                    self.lead(&js_if.if_token.trivia, Sep::Space, &cont);
                    let mut flat = Flat::new();
                    let _ = js_if_flat(&mut flat, js_if, Sep::Lead);
                    if flat.ok && self.fits(width(&flat.text)) {
                        self.push(&flat.text);
                    } else {
                        self.js_if(js_if, indent)?;
                    }
                }
                JsElse::Block(braced) => {
                    self.tok(&braced.brace.open_trivia, "{", Sep::Space, &cont);
                    self.js_block(&braced.block, &braced.brace.close_trivia, &cont, indent)?;
                }
            }
        }
        Ok(())
    }

    /// The items of a list of ids and its `)`, after the `(`: flat (`(#a #b)`) if they
    /// fit on the line and hold no comment (after `(`, between items or before `)`),
    /// else each item on its own line one level deeper than `cont` (the attribute's line)
    /// and `)` on its own line at `cont`.
    fn id_ref_list(&mut self, items: &[IdRefItem], close_trivia: &str, cont: &str) -> Result {
        // `first: false`: the trivia before the first item is checked for comments too.
        let mut flat = Flat {
            text: Code::default(),
            first: false,
            ok: true,
        };
        flat_id_ref_list_rest(&mut flat, items, close_trivia);
        if flat.ok && self.fits(width(&flat.text)) {
            self.push(&flat.text);
            return Ok(());
        }
        let deeper = deeper(cont);
        let mut at_start = false;
        for item in items {
            self.gap(&item.pound.trivia, &deeper, &mut at_start, false);
            self.newline(&deeper, false);
            self.id_ref_item(item, Sep::Lead, &deeper)?;
        }
        self.gap(close_trivia, &deeper, &mut at_start, false);
        self.newline(cont, false);
        self.push(")");
        Ok(())
    }

    fn id_ref_item(&mut self, item: &IdRefItem, sep: Sep, cont: &str) -> Result {
        self.tok(&item.pound.trivia, "#", sep, cont);
        self.id_ref_value(&item.value, Sep::Tight, cont)
    }

    /// An element whose head overflows with its last value; the body follows the value's last
    /// line. Prints nothing and returns `false` if the value's first line, or its last line
    /// with what follows it, does not fit.
    fn overflowing_element(
        &mut self,
        element: &Element,
        overflow: &Overflow<'_>,
        indent: &str,
        trail: usize,
    ) -> Result<bool> {
        if !self.fits(overflow.first_line_width) {
            return Ok(false);
        }
        let start = self.out.text.len();
        self.push(&overflow.before);
        self.markup(overflow.value, Sep::Tight, indent, 0)?;
        let after = match &element.body {
            ElementBody::Void(_) => 1 + trail,
            ElementBody::VoidSlash(_) => return Err(Unsupported("void element with `/`")),
            ElementBody::Block(block) if is_empty_block(block) => 3 + trail,
            ElementBody::Block(_) => 2,
        };
        if !self.fits(after) {
            self.out.text.truncate(start);
            return Ok(false);
        }
        match &element.body {
            ElementBody::Block(block) if !is_empty_block(block) => {
                self.block(block, Sep::Space, indent, trail)?;
            }
            ElementBody::Block(_) => self.push(" {}"),
            _ => self.push(";"),
        }
        Ok(true)
    }

    /// An element whose head does not fit (or holds a comment or a multi-line fragment):
    /// the name and the attached classes and ids on the first line, every further
    /// attribute on its own line one level deeper, then the body.
    fn wrapped_element(&mut self, element: &Element, indent: &str) -> Result {
        let cont = deeper(indent);
        let start_lines = self.line_count();
        if let Some(name) = &element.name {
            self.name(name, Sep::Lead, &cont);
        }
        let seps = attr_seps(element, Sep::Lead);
        // The attached run stays on the first line if it fits there; otherwise only its
        // first class or id does, and the others move like the remaining attributes.
        let run = element
            .attrs
            .iter()
            .take_while(|attr| is_class_or_id(attr))
            .count();
        let mut first_line = Flat::new();
        if let Some(name) = &element.name {
            flat_name(&mut first_line, name, Sep::Lead);
        }
        for (attr, sep) in element.attrs.iter().zip(&seps).take(run) {
            flat_attr(&mut first_line, attr, *sep);
        }
        let keep_run = !first_line.ok || self.fits(width(&first_line.text));
        let keep = if keep_run { run } else { run.min(1) };
        for (index, (attr, sep)) in element.attrs.iter().zip(seps).enumerate() {
            if index < keep {
                self.attr(attr, sep, &cont)?;
            } else {
                let mut at_start = false;
                self.gap(attr_lead(attr), &cont, &mut at_start, false);
                self.newline(&cont, false);
                self.attr(attr, Sep::Lead, &cont)?;
            }
        }
        match &element.body {
            ElementBody::Void(semi) => self.tok(&semi.trivia, ";", Sep::Tight, &cont),
            ElementBody::VoidSlash(_) => return Err(Unsupported("void element with `/`")),
            ElementBody::Block(block) if is_empty_block(block) => {
                self.tok(&block.brace.open_trivia, "{", Sep::Space, &cont);
                self.push("}");
            }
            ElementBody::Block(block) => {
                let open = &block.brace.open_trivia;
                if self.line_count() == start_lines && !has_comment(open) {
                    self.push(" {");
                } else {
                    let mut at_start = false;
                    self.gap(open, &cont, &mut at_start, false);
                    self.newline(indent, false);
                    self.push("{");
                }
                self.children(
                    &block.markups.markups,
                    &block.brace.close_trivia,
                    &cont,
                    indent,
                )?;
            }
        }
        Ok(())
    }

    fn control<E: Elem>(
        &mut self,
        control_flow: &ControlFlow<E>,
        sep: Sep,
        indent: &str,
        trail: usize,
    ) -> Result {
        let cont = deeper(indent);
        self.lead(&control_flow.at.trivia, sep, &cont);
        let mut flat = Flat::new();
        flat_control(&mut flat, control_flow, Sep::Lead);
        if flat.ok && self.fits(width(&flat.text) + trail) {
            self.push(&flat.text);
            return Ok(());
        }
        self.push("@");
        match &control_flow.kind {
            ControlFlowKind::Let(local) => self.rust(local, Sep::Tight, &cont)?,
            ControlFlowKind::If(if_expr) => self.if_expr(if_expr, Sep::Tight, indent)?,
            ControlFlowKind::For(for_expr) => {
                self.tok(&for_expr.for_token.trivia, "for", Sep::Tight, &cont);
                self.rust(&for_expr.pat, Sep::Space, &cont)?;
                self.tok(&for_expr.in_token.trivia, "in", Sep::Space, &cont);
                self.rust(&for_expr.expr, Sep::Space, &cont)?;
                self.block(&for_expr.body, Sep::Space, indent, trail)?;
            }
            ControlFlowKind::While(while_expr) => {
                self.tok(&while_expr.while_token.trivia, "while", Sep::Tight, &cont);
                self.rust(&while_expr.cond, Sep::Space, &cont)?;
                self.block(&while_expr.body, Sep::Space, indent, trail)?;
            }
            ControlFlowKind::Match(match_expr) => self.match_expr(match_expr, indent)?,
        }
        Ok(())
    }

    /// An `@if` chain that is not flat: every branch expanded, `} @else {` on one line.
    fn if_expr<E: Elem>(&mut self, if_expr: &IfExpr<E>, sep: Sep, indent: &str) -> Result {
        let cont = deeper(indent);
        self.tok(&if_expr.if_token.trivia, "if", sep, &cont);
        self.rust(&if_expr.cond, Sep::Space, &cont)?;
        self.expanded_block(&if_expr.then_branch, indent)?;
        if let Some((at, else_token, branch)) = &if_expr.else_branch {
            self.tok(&at.trivia, "@", Sep::Space, &cont);
            self.tok(&else_token.trivia, "else", Sep::Tight, &cont);
            match &**branch {
                IfOrBlock::If(if_expr) => self.if_expr(if_expr, Sep::Space, indent)?,
                IfOrBlock::Block(block) => self.expanded_block(block, indent)?,
            }
        }
        Ok(())
    }

    /// `@match`: each arm on its own line, `pat if guard => body,`.
    fn match_expr<E: Elem>(&mut self, match_expr: &MatchExpr<E>, indent: &str) -> Result {
        let cont = deeper(indent);
        self.tok(&match_expr.match_token.trivia, "match", Sep::Tight, &cont);
        self.rust(&match_expr.expr, Sep::Space, &cont)?;
        self.tok(&match_expr.brace.open_trivia, "{", Sep::Space, &cont);
        let close_trivia = &match_expr.brace.close_trivia;
        if match_expr.arms.is_empty() && !has_comment(close_trivia) {
            self.push("}");
            return Ok(());
        }
        let arm_indent = cont;
        let arm_cont = deeper(&arm_indent);
        let mut at_start = true;
        for arm in &match_expr.arms {
            let blank = self.gap(&arm.pat.trivia, &arm_indent, &mut at_start, true);
            self.newline(&arm_indent, blank);
            at_start = false;
            self.rust(&arm.pat, Sep::Lead, &arm_cont)?;
            if let Some((if_token, guard)) = &arm.guard {
                self.tok(&if_token.trivia, "if", Sep::Space, &arm_cont);
                self.rust(guard, Sep::Space, &arm_cont)?;
            }
            self.tok(&arm.fat_arrow.trivia, "=>", Sep::Space, &arm_cont);
            let trail = usize::from(arm.comma.is_some());
            self.markup(&arm.body, Sep::Space, &arm_indent, trail)?;
            if let Some(comma) = &arm.comma {
                self.tok(&comma.trivia, ",", Sep::Tight, &arm_cont);
            }
        }
        self.gap(close_trivia, &arm_indent, &mut at_start, true);
        self.newline(indent, false);
        self.push("}");
        Ok(())
    }
}

/// The smallest byte offset of a located span in `tokens`.
fn first_byte(tokens: TokenStream) -> Option<usize> {
    let mut first: Option<usize> = None;
    visit_spans(tokens, &mut |range, _| {
        if range != (0..0) {
            first = Some(first.map_or(range.start, |first| first.min(range.start)));
        }
    });
    first
}

/// The byte ranges of all literals in `tokens` (the only tokens that can span lines).
fn literal_ranges(tokens: TokenStream, ranges: &mut Vec<Range<usize>>) {
    visit_spans(tokens, &mut |range, is_literal| {
        if is_literal {
            ranges.push(range);
        }
    });
}

fn visit_spans(tokens: TokenStream, f: &mut impl FnMut(Range<usize>, bool)) {
    for tree in tokens {
        match tree {
            TokenTree::Group(group) => {
                f(group.span_open().byte_range(), false);
                visit_spans(group.stream(), f);
                f(group.span_close().byte_range(), false);
            }
            TokenTree::Literal(literal) => f(literal.span().byte_range(), true),
            other => f(other.span().byte_range(), false),
        }
    }
}

/// The indent (in chars) of the line of `file` that holds byte `offset`.
fn source_line_indent(file: &str, offset: usize) -> usize {
    let offset = offset.min(file.len());
    let start = file
        .get(..offset)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |index| index + 1);
    let line = file.get(start..).unwrap_or_default();
    width(line) - width(line.trim_start_matches([' ', '\t']))
}
