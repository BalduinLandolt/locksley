//! In-order walk over the leaves of the AST, shared by trivia attachment, printing and
//! span computation.
//!
//! A leaf is a template token, an opening or closing delimiter, a Rust fragment or an
//! error node. Leaves are visited in source order, so a walk sees exactly the consumed
//! tokens of the template, in order.

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::ToTokens;
use syn::{
    punctuated::Pair,
    token::{Brace, Bracket, Paren},
};

use crate::ast::{
    Attribute, AttributeType, Block, ControlFlow, ControlFlowKind, Delim, Element, ElementBody,
    ElementId, ErrorNode, ForExpr, HtmlName, HtmlNameFragment, HtmlNameOrMarkup, HtmlNamePunct,
    IdFragment, IdHole, IdName, IdRefItem, IdRefValue, IfExpr, IfOrBlock, JsMacro, Markup, Markups,
    MatchArm, MatchExpr, NoElement, Rust, Template, Toggler, Tok, Trivia, WhileExpr,
};

/// One leaf, with mutable access to its trivia (and text, for Rust fragments and error
/// nodes).
pub(crate) enum Leaf<'a> {
    /// A template token; `tokens` holds its token tree(s) (one, or several for a
    /// multi-character punctuation such as `=>`).
    Token {
        trivia: &'a mut Trivia,
        tokens: TokenStream,
    },
    /// An opening or closing delimiter.
    Delim {
        trivia: &'a mut Trivia,
        span: Span,
        text: &'static str,
    },
    /// A Rust fragment or an error node: verbatim text in tools mode, tokens always.
    Text {
        trivia: &'a mut Trivia,
        text: &'a mut Option<String>,
        tokens: TokenStream,
    },
}

/// A callback receiving leaves.
pub(crate) type Visit<'v> = dyn FnMut(Leaf<'_>) + 'v;

/// AST nodes whose leaves can be walked.
pub(crate) trait Walk {
    fn walk(&mut self, visit: &mut Visit<'_>);
}

/// Delimiter tokens (`{}`, `()`, `[]`).
pub(crate) trait DelimToken {
    const OPEN: &'static str;
    const CLOSE: &'static str;
    fn open_span(&self) -> Span;
    fn close_span(&self) -> Span;
}

macro_rules! delim_token {
    ($ty:ty, $open:literal, $close:literal) => {
        impl DelimToken for $ty {
            const OPEN: &'static str = $open;
            const CLOSE: &'static str = $close;
            fn open_span(&self) -> Span {
                self.span.open()
            }
            fn close_span(&self) -> Span {
                self.span.close()
            }
        }
    };
}

delim_token!(Brace, "{", "}");
delim_token!(Paren, "(", ")");
delim_token!(Bracket, "[", "]");

pub(crate) fn open<D: DelimToken>(delim: &mut Delim<D>, visit: &mut Visit<'_>) {
    visit(Leaf::Delim {
        trivia: &mut delim.open_trivia,
        span: delim.token.open_span(),
        text: D::OPEN,
    });
}

pub(crate) fn close<D: DelimToken>(delim: &mut Delim<D>, visit: &mut Visit<'_>) {
    visit(Leaf::Delim {
        trivia: &mut delim.close_trivia,
        span: delim.token.close_span(),
        text: D::CLOSE,
    });
}

impl<T: ToTokens> Walk for Tok<T> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        visit(Leaf::Token {
            trivia: &mut self.trivia,
            tokens: self.token.to_token_stream(),
        });
    }
}

impl<T: ToTokens> Walk for Rust<T> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        visit(Leaf::Text {
            trivia: &mut self.trivia,
            text: &mut self.text,
            tokens: self.node.to_token_stream(),
        });
    }
}

impl Walk for ErrorNode {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        let tokens = self.token_stream();
        visit(Leaf::Text {
            trivia: &mut self.trivia,
            text: &mut self.text,
            tokens,
        });
    }
}

impl<T: Walk> Walk for Option<T> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        if let Some(inner) = self {
            inner.walk(visit);
        }
    }
}

impl<T: Walk> Walk for Box<T> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        (**self).walk(visit);
    }
}

impl Walk for Template {
    /// Walks the markups; the trailing trivia is not a leaf.
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.markups.walk(visit);
    }
}

impl<E: Walk> Walk for Markups<E> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        for markup in &mut self.markups {
            markup.walk(visit);
        }
    }
}

impl<E: Walk> Walk for Markup<E> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::Block(block) => block.walk(visit),
            Self::Lit(lit) => lit.lit.walk(visit),
            Self::Splice { paren, expr } => {
                open(paren, visit);
                expr.walk(visit);
                close(paren, visit);
            }
            Self::Element(element) => element.walk(visit),
            Self::ControlFlow(control_flow) => control_flow.walk(visit),
            Self::Semi(semi) => semi.walk(visit),
            Self::Error(error) => error.walk(visit),
            Self::StrayKeyword { keyword, markup } => {
                keyword.walk(visit);
                markup.walk(visit);
            }
        }
    }
}

impl Walk for NoElement {
    fn walk(&mut self, _visit: &mut Visit<'_>) {
        match *self {}
    }
}

impl Walk for Element {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.name.walk(visit);
        for attr in &mut self.attrs {
            attr.walk(visit);
        }
        match &mut self.body {
            ElementBody::Void(semi) => semi.walk(visit),
            ElementBody::VoidSlash(slash) => slash.walk(visit),
            ElementBody::Block(block) => block.walk(visit),
        }
    }
}

impl<E: Walk> Walk for Block<E> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        open(&mut self.brace, visit);
        self.markups.walk(visit);
        close(&mut self.brace, visit);
    }
}

impl Walk for Attribute {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::Class { dot, name, toggler } => {
                dot.walk(visit);
                name.walk(visit);
                toggler.walk(visit);
            }
            Self::Id { pound, id } => {
                pound.walk(visit);
                id.walk(visit);
            }
            Self::Named {
                name,
                question,
                attr_type,
            } => {
                name.walk(visit);
                question.walk(visit);
                match attr_type {
                    AttributeType::Normal { eq, value } => {
                        eq.walk(visit);
                        value.walk(visit);
                    }
                    AttributeType::Optional { eq, toggler } => {
                        eq.walk(visit);
                        toggler.walk(visit);
                    }
                    AttributeType::Empty(toggler) => toggler.walk(visit),
                    AttributeType::IdRef { eq, item } => {
                        eq.walk(visit);
                        item.walk(visit);
                    }
                    AttributeType::IdRefList { eq, paren, items } => {
                        eq.walk(visit);
                        open(paren, visit);
                        for item in items {
                            item.walk(visit);
                        }
                        close(paren, visit);
                    }
                    AttributeType::Js { eq, js } => {
                        eq.walk(visit);
                        js.walk(visit);
                    }
                    AttributeType::Signal { eq, dollar, name } => {
                        eq.walk(visit);
                        dollar.walk(visit);
                        name.walk(visit);
                    }
                }
            }
        }
    }
}

impl Walk for JsMacro {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.name.walk(visit);
        self.bang.walk(visit);
        open(&mut self.brace, visit);
        self.block.walk(visit);
        close(&mut self.brace, visit);
    }
}

impl Walk for IdRefItem {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.pound.walk(visit);
        self.value.walk(visit);
    }
}

impl Walk for IdRefValue {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::Name(name) => name.walk(visit),
            Self::Splice { paren, expr } => {
                open(paren, visit);
                expr.walk(visit);
                close(paren, visit);
            }
        }
    }
}

impl Walk for ElementId {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::Value(value) => value.walk(visit),
            Self::Markup(markup) => markup.walk(visit),
        }
    }
}

impl Walk for IdName {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        for pair in self.name.pairs_mut() {
            let (fragment, punct) = match pair {
                Pair::Punctuated(fragment, punct) => (fragment, Some(punct)),
                Pair::End(fragment) => (fragment, None),
            };
            match fragment {
                IdFragment::Name(fragment) => walk_fragment(fragment, visit),
                IdFragment::Hole(hole) => hole.walk(visit),
            }
            if let Some(punct) = punct {
                walk_punct(punct, visit);
            }
        }
    }
}

impl Walk for IdHole {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        open(&mut self.paren, visit);
        self.expr.walk(visit);
        close(&mut self.paren, visit);
    }
}

impl Walk for HtmlNameOrMarkup {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::HtmlName(name) => name.walk(visit),
            Self::Markup(markup) => markup.walk(visit),
        }
    }
}

impl Walk for HtmlName {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        for pair in self.name.pairs_mut() {
            let (fragment, punct) = match pair {
                Pair::Punctuated(fragment, punct) => (fragment, Some(punct)),
                Pair::End(fragment) => (fragment, None),
            };
            walk_fragment(fragment, visit);
            if let Some(punct) = punct {
                walk_punct(punct, visit);
            }
        }
    }
}

fn walk_fragment(fragment: &mut HtmlNameFragment, visit: &mut Visit<'_>) {
    match fragment {
        HtmlNameFragment::Ident(ident) => ident.walk(visit),
        HtmlNameFragment::LitInt(lit) => lit.walk(visit),
        HtmlNameFragment::LitStr(lit) => lit.walk(visit),
        HtmlNameFragment::Empty => {}
    }
}

fn walk_punct(punct: &mut HtmlNamePunct, visit: &mut Visit<'_>) {
    match punct {
        HtmlNamePunct::Colon(colon) => colon.walk(visit),
        HtmlNamePunct::Hyphen(hyphen) => hyphen.walk(visit),
        HtmlNamePunct::Dot(dot) => dot.walk(visit),
    }
}

impl Walk for Toggler {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        open(&mut self.bracket, visit);
        self.cond.walk(visit);
        close(&mut self.bracket, visit);
    }
}

impl<E: Walk> Walk for ControlFlow<E> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.at.walk(visit);
        match &mut self.kind {
            ControlFlowKind::Let(local) => local.walk(visit),
            ControlFlowKind::If(if_expr) => if_expr.walk(visit),
            ControlFlowKind::For(for_expr) => for_expr.walk(visit),
            ControlFlowKind::While(while_expr) => while_expr.walk(visit),
            ControlFlowKind::Match(match_expr) => match_expr.walk(visit),
        }
    }
}

impl<E: Walk> Walk for IfExpr<E> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.if_token.walk(visit);
        self.cond.walk(visit);
        self.then_branch.walk(visit);
        if let Some((at, else_token, branch)) = &mut self.else_branch {
            at.walk(visit);
            else_token.walk(visit);
            match &mut **branch {
                IfOrBlock::If(if_expr) => if_expr.walk(visit),
                IfOrBlock::Block(block) => block.walk(visit),
            }
        }
    }
}

impl<E: Walk> Walk for ForExpr<E> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.for_token.walk(visit);
        self.pat.walk(visit);
        self.in_token.walk(visit);
        self.expr.walk(visit);
        self.body.walk(visit);
    }
}

impl<E: Walk> Walk for WhileExpr<E> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.while_token.walk(visit);
        self.cond.walk(visit);
        self.body.walk(visit);
    }
}

impl<E: Walk> Walk for MatchExpr<E> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.match_token.walk(visit);
        self.expr.walk(visit);
        open(&mut self.brace, visit);
        for arm in &mut self.arms {
            arm.walk(visit);
        }
        close(&mut self.brace, visit);
    }
}

impl<E: Walk> Walk for MatchArm<E> {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.pat.walk(visit);
        if let Some((if_token, guard)) = &mut self.guard {
            if_token.walk(visit);
            guard.walk(visit);
        }
        self.fat_arrow.walk(visit);
        self.body.walk(visit);
        self.comma.walk(visit);
    }
}

/// Visits the spans of a token stream in order, descending into groups (opening
/// delimiter, contents, closing delimiter).
pub(crate) fn for_each_span(tokens: TokenStream, f: &mut impl FnMut(Span)) {
    for tree in tokens {
        match tree {
            TokenTree::Group(group) => {
                f(group.span_open());
                for_each_span(group.stream(), f);
                f(group.span_close());
            }
            other => f(other.span()),
        }
    }
}

/// The first and last span of a node, for diagnostics that cover the whole node.
pub(crate) fn span_range(node: &mut impl Walk) -> Option<(Span, Span)> {
    let mut range: Option<(Span, Span)> = None;
    node.walk(&mut |leaf| {
        let mut record = |span: Span| {
            range = Some(match range {
                Some((first, _)) => (first, span),
                None => (span, span),
            });
        };
        match leaf {
            Leaf::Token { tokens, .. } | Leaf::Text { tokens, .. } => {
                for_each_span(tokens, &mut record);
            }
            Leaf::Delim { span, .. } => record(span),
        }
    });
    range
}
