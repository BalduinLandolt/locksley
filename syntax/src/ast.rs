// Derived from maud_macros-0.28.0/src/ast.rs (the AST types; parsing is in parse.rs).

//! The template AST.
//!
//! The shape follows Maud's AST with three additions: every token the parser consumes is
//! stored (so the tree prints back losslessly), leaves carry the trivia (whitespace and
//! comments) before them, and skipped input is kept in [`ErrorNode`]s.

#![expect(
    clippy::large_enum_variant,
    reason = "a tree is built once per template; boxing the `syn` nodes adds only noise"
)]

use std::fmt::{self, Display, Formatter};

use proc_macro2::{Ident, TokenStream, TokenTree};
use quote::ToTokens;
use syn::{
    Expr, Lit, Local, Pat,
    punctuated::{Pair, Punctuated},
    token::{Brace, Bracket, Paren},
};

/// Whitespace and comments before a token, verbatim. Empty in macro mode.
pub type Trivia = String;

/// Token types used in the AST (`syn`'s, re-exported so codegen and tools name them
/// the same way).
pub use syn::token::{
    At, Colon, Comma, Dollar, Dot, Else, Eq, FatArrow, For, If, In, Match, Minus, Not, Pound,
    Question, Semi, Slash, While,
};

use crate::js::JsBlock;

/// A template token (punctuation, keyword, identifier or literal) with the trivia before
/// it.
#[derive(Debug, Clone)]
pub struct Tok<T> {
    /// The token.
    pub token: T,
    /// Whitespace and comments before the token.
    pub trivia: Trivia,
}

impl<T> Tok<T> {
    /// Wraps a token with empty trivia.
    pub fn new(token: T) -> Self {
        Self {
            token,
            trivia: Trivia::new(),
        }
    }
}

/// A delimiter pair (`{}`, `()` or `[]`) with the trivia before the opening and before
/// the closing delimiter.
#[derive(Debug, Clone)]
pub struct Delim<D> {
    /// The delimiter pair, with both spans.
    pub token: D,
    /// Trivia before the opening delimiter.
    pub open_trivia: Trivia,
    /// Trivia before the closing delimiter.
    pub close_trivia: Trivia,
}

impl<D> Delim<D> {
    /// Wraps a delimiter token with empty trivia.
    pub fn new(token: D) -> Self {
        Self {
            token,
            open_trivia: Trivia::new(),
            close_trivia: Trivia::new(),
        }
    }
}

/// A fragment of Rust code with the trivia before it.
///
/// Code generation uses `node`, the printer uses `text`.
#[derive(Debug, Clone)]
pub struct Rust<T> {
    /// The parsed `syn` node.
    pub node: T,
    /// Trivia before the first token.
    pub trivia: Trivia,
    /// In tools mode, the verbatim source from the first to the last token, inner comments
    /// and spacing included.
    pub text: Option<String>,
}

impl<T> Rust<T> {
    /// Wraps a node with empty trivia and no text.
    pub fn new(node: T) -> Self {
        Self {
            node,
            trivia: Trivia::new(),
            text: None,
        }
    }
}

/// Token trees the parser skipped after a hard error. Code generation emits nothing for
/// it (the error is reported as a [`Diagnostic`](crate::Diagnostic)); the printer prints
/// its text.
#[derive(Debug, Clone)]
pub struct ErrorNode {
    /// The skipped tokens; never empty.
    pub tokens: Vec<TokenTree>,
    /// Trivia before the first skipped token.
    pub trivia: Trivia,
    /// In tools mode, the verbatim source of the skipped tokens.
    pub text: Option<String>,
}

impl ErrorNode {
    /// The skipped tokens as a stream.
    pub fn token_stream(&self) -> TokenStream {
        self.tokens.iter().cloned().collect()
    }
}

/// The root of a parsed template.
#[derive(Debug, Clone)]
pub struct Template {
    /// The top-level markups.
    pub markups: Markups<Element>,
    /// Trivia after the last token.
    pub trailing: Trivia,
    /// True when the template was parsed from source text (`parse_str`): trivia and the
    /// `text` of Rust fragments and error nodes are filled in and printing is lossless.
    pub from_source: bool,
}

/// A sequence of markups.
#[derive(Debug, Clone)]
pub struct Markups<E> {
    /// The markups, in source order.
    pub markups: Vec<Markup<E>>,
}

/// One piece of markup. `E` is [`Element`] where elements are allowed and
/// [`NoElement`] in attribute contexts.
#[derive(Debug, Clone)]
pub enum Markup<E> {
    /// `{ .. }`.
    Block(Block<E>),
    /// A literal, normally a string.
    Lit(HtmlLit),
    /// `(expr)`.
    Splice {
        /// The parentheses.
        paren: Delim<Paren>,
        /// The spliced expression.
        expr: Rust<Expr>,
    },
    /// An element.
    Element(E),
    /// `@if`, `@for`, `@while`, `@match` or `@let`.
    ControlFlow(ControlFlow<E>),
    /// A stray `;`.
    Semi(Tok<Semi>),
    /// Skipped input after a hard error.
    Error(ErrorNode),
    /// A Rust keyword written without `@` (`if`, `else`, `for`, `while`, `match`, `let`).
    /// It is reported and skipped; `markup` is what follows it, generated as usual.
    StrayKeyword {
        /// The keyword.
        keyword: Tok<Ident>,
        /// The markup after the keyword.
        markup: Box<Markup<E>>,
    },
}

/// The element type of attribute contexts, where elements are not allowed. It has no
/// values.
#[derive(Debug, Clone)]
pub enum NoElement {}

impl From<NoElement> for Element {
    fn from(value: NoElement) -> Self {
        match value {}
    }
}

/// An element: `name attrs { body }` or `name attrs;`. Without a name it is a `div`.
#[derive(Debug, Clone)]
pub struct Element {
    /// The tag name; `None` for the implicit `div`.
    pub name: Option<HtmlName>,
    /// Classes, ids and named attributes, in source order.
    pub attrs: Vec<Attribute>,
    /// `;` or the braced body.
    pub body: ElementBody,
}

/// The body of an element.
#[derive(Debug, Clone)]
pub enum ElementBody {
    /// A void element, `br;`.
    Void(Tok<Semi>),
    /// A void element written `br /`. Reported (Maud requires `;`), generated like
    /// [`ElementBody::Void`].
    VoidSlash(Tok<Slash>),
    /// `{ .. }`.
    Block(Block<Element>),
}

/// A braced block of markups.
#[derive(Debug, Clone)]
pub struct Block<E> {
    /// The braces.
    pub brace: Delim<Brace>,
    /// The markups inside.
    pub markups: Markups<E>,
}

/// An attribute of an element.
#[derive(Debug, Clone)]
pub enum Attribute {
    /// `.name` or `.name[toggler]`.
    Class {
        /// The `.`.
        dot: Tok<Dot>,
        /// The class name or a markup that renders it.
        name: HtmlNameOrMarkup,
        /// The condition of a toggled class.
        toggler: Option<Toggler>,
    },
    /// `#name`, `#name-(expr)`, `#(expr)` or `#{ .. }`.
    Id {
        /// The `#`.
        pound: Tok<Pound>,
        /// What follows the `#`.
        id: ElementId,
    },
    /// `name=value`, `name=[toggler]`, `name` or `name[toggler]`.
    Named {
        /// The attribute name.
        name: HtmlName,
        /// The legacy `?` after the name (`name?[toggler]`), accepted and ignored as in
        /// Maud.
        question: Option<Tok<Question>>,
        /// The value part.
        attr_type: AttributeType,
    },
}

/// A class or id name: a literal name or a markup (splice, block, ...).
#[derive(Debug, Clone)]
pub enum HtmlNameOrMarkup {
    /// A literal name.
    HtmlName(HtmlName),
    /// A splice, block or other markup.
    Markup(Markup<NoElement>),
}

/// What follows the `#` of an element's id.
#[derive(Debug, Clone)]
pub enum ElementId {
    /// `#name`, `# "name"`, `#name-(expr)` (an id family) or `#(expr)`: the same values
    /// as an id-reference item.
    Value(IdRefValue),
    /// Any other markup Maud accepts after `#`, such as the block `#{ .. }`. Not
    /// checked; it renders as written.
    Markup(Markup<NoElement>),
}

/// The value part of a named attribute.
#[derive(Debug, Clone)]
pub enum AttributeType {
    /// `=value`.
    Normal {
        /// The `=`.
        eq: Tok<Eq>,
        /// The value.
        value: Markup<NoElement>,
    },
    /// `=[option]`: rendered when the option is `Some`.
    Optional {
        /// The `=`.
        eq: Tok<Eq>,
        /// The bracketed option.
        toggler: Toggler,
    },
    /// No value, optionally toggled: `name` or `name[cond]`.
    Empty(Option<Toggler>),
    /// `=#name`, `=# "name"` or `=#(expr)`: one id-reference item.
    ///
    /// Only valid on the id-reference attributes, which [`check`](crate::check) checks, not
    /// the parser. For `#(expr)` the lint `spliced_id_reference` suggests `=(expr)`.
    IdRef {
        /// The `=`.
        eq: Tok<Eq>,
        /// The referenced id.
        item: IdRefItem,
    },
    /// `=(#a #b ..)`: a list of id-reference items in parentheses.
    ///
    /// A parenthesised group whose first token is `#`; any other `(..)` is a
    /// [`Normal`](Self::Normal) splice. Only valid on the list-valued id-reference
    /// attributes, which [`check`](crate::check) checks, not the parser; one item is valid on
    /// each id-reference attribute (the lint `id_list_of_one`).
    IdRefList {
        /// The `=`.
        eq: Tok<Eq>,
        /// The parentheses.
        paren: Delim<Paren>,
        /// The referenced ids; never empty.
        items: Vec<IdRefItem>,
    },
    /// `=js!{ .. }`: a `js!` value parsed by the template itself.
    ///
    /// Only valid on Datastar attributes that take a `js!` value; that is checked by
    /// [`check`](crate::check).
    Js {
        /// The `=`.
        eq: Tok<Eq>,
        /// The `js!` invocation.
        js: JsMacro,
    },
    /// `=$name`: a signal reference.
    ///
    /// Only valid on `data-bind`, `data-indicator` and `data-ref`; that is checked by
    /// [`check`](crate::check).
    Signal {
        /// The `=`.
        eq: Tok<Eq>,
        /// The `$`.
        dollar: Tok<Dollar>,
        /// The signal name.
        name: Tok<Ident>,
    },
}

/// `js!{ .. }` as an attribute value.
#[derive(Debug, Clone)]
pub struct JsMacro {
    /// `js`.
    pub name: Tok<Ident>,
    /// The `!`.
    pub bang: Tok<Not>,
    /// The braces.
    pub brace: Delim<Brace>,
    /// The parsed `js!` body.
    pub block: JsBlock,
}

/// One item of an id-reference value: `#name`, `# "name"` or `#(expr)`.
#[derive(Debug, Clone)]
pub struct IdRefItem {
    /// The `#`.
    pub pound: Tok<Pound>,
    /// What follows the `#`.
    pub value: IdRefValue,
}

/// What follows the `#` of an id-reference item.
#[derive(Debug, Clone)]
pub enum IdRefValue {
    /// `#name`, `# "name"` or an id family `#name-(expr)`. A quoted id keeps a space after
    /// `#`, because Rust 2024 reserves `#"`.
    Name(IdName),
    /// `#(expr)`: one spliced id.
    Splice {
        /// The parentheses.
        paren: Delim<Paren>,
        /// The expression that gives the id.
        expr: Rust<Expr>,
    },
}

/// An id name: an [`HtmlName`] in which a `-` may be followed by a hole, `(expr)`.
///
/// A name with a hole is an id family (`book-(id)`, `shelf-(row)-(id)`): it renders the
/// text around the holes and the value of each hole. The parser accepts a hole after any
/// `-` (also an empty one, or after `:`); the rules (a hole holds a value, `-` on both
/// sides, no quoted parts) are [`check`](crate::check)'s.
#[derive(Debug, Clone)]
pub struct IdName {
    /// The fragments and their separators.
    pub name: Punctuated<IdFragment, HtmlNamePunct>,
}

impl IdName {
    /// Whether the name has a hole (an id family).
    pub fn has_holes(&self) -> bool {
        self.name
            .iter()
            .any(|fragment| matches!(fragment, IdFragment::Hole(_)))
    }

    /// The holes, in order.
    pub fn holes(&self) -> impl Iterator<Item = &IdHole> {
        self.name.iter().filter_map(|fragment| match fragment {
            IdFragment::Hole(hole) => Some(hole),
            IdFragment::Name(_) => None,
        })
    }

    /// The name as an [`HtmlName`] when it has no hole (a fixed id).
    pub fn plain(&self) -> Option<HtmlName> {
        let mut name = Punctuated::new();
        for pair in self.name.pairs() {
            let IdFragment::Name(fragment) = pair.value() else {
                return None;
            };
            name.push_value(fragment.clone());
            if let Some(punct) = pair.punct() {
                name.push_punct((*punct).clone());
            }
        }
        Some(HtmlName { name })
    }
}

impl Display for IdName {
    /// The name as written, a hole as `(expr)`.
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        for pair in self.name.pairs() {
            match pair.value() {
                IdFragment::Name(fragment) => fragment.fmt(f)?,
                IdFragment::Hole(hole) => hole.fmt(f)?,
            }
            if let Some(punct) = pair.punct() {
                punct.fmt(f)?;
            }
        }
        Ok(())
    }
}

/// One fragment of an [`IdName`]: a name fragment or a hole.
#[derive(Debug, Clone)]
pub enum IdFragment {
    /// Literal text.
    Name(HtmlNameFragment),
    /// `(expr)`.
    Hole(IdHole),
}

/// A hole of an id family: `(expr)`. `expr` is `None` for an empty `()`, which the check
/// reports.
#[derive(Debug, Clone)]
pub struct IdHole {
    /// The parentheses.
    pub paren: Delim<Paren>,
    /// The expression; `None` for `()`.
    pub expr: Option<Rust<Expr>>,
}

impl Display for IdHole {
    /// `(expr)`, the expression as its tokens print.
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match &self.expr {
            Some(expr) => {
                let text = expr
                    .text
                    .clone()
                    .unwrap_or_else(|| expr.node.to_token_stream().to_string());
                write!(f, "({text})")
            }
            None => f.write_str("()"),
        }
    }
}

/// An HTML name such as `data-foo:bar`: fragments separated by `-`, `:` or `.`.
///
/// A `.` separates only in a named attribute's name that starts with `data-`, after a `:`
/// or a fragment with `__` (Datastar signal paths and modifier tags:
/// `data-bind:form.title`, `data-on:input__debounce.300ms`).
#[derive(Debug, Clone)]
pub struct HtmlName {
    /// The fragments and their separators.
    pub name: Punctuated<HtmlNameFragment, HtmlNamePunct>,
}

impl Display for HtmlName {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        for pair in self.name.pairs() {
            match pair {
                Pair::Punctuated(fragment, punct) => {
                    fragment.fmt(f)?;
                    punct.fmt(f)?;
                }
                Pair::End(fragment) => fragment.fmt(f)?,
            }
        }
        Ok(())
    }
}

/// One fragment of an [`HtmlName`]. Bare (`Ident`) and quoted (`LitStr`) fragments stay
/// distinct.
#[derive(Debug, Clone)]
pub enum HtmlNameFragment {
    /// A bare word.
    Ident(Tok<Ident>),
    /// A bare integer, such as `300ms` or `2`.
    LitInt(Tok<syn::LitInt>),
    /// A quoted part.
    LitStr(Tok<syn::LitStr>),
    /// No token, as in a name that starts with `-`.
    Empty,
}

impl Display for HtmlNameFragment {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Self::Ident(ident) => ident.token.fmt(f),
            Self::LitInt(lit) => lit.token.fmt(f),
            Self::LitStr(lit) => lit.token.value().fmt(f),
            Self::Empty => Ok(()),
        }
    }
}

/// The separator between name fragments.
#[derive(Debug, Clone)]
pub enum HtmlNamePunct {
    /// `:`.
    Colon(Tok<Colon>),
    /// `-`.
    Hyphen(Tok<Minus>),
    /// `.` before a modifier tag or a signal path segment, only in a named attribute's
    /// name that starts with `data-`, after a `:` or a fragment that contains `__`
    /// (`data-on:input__debounce.300ms.leading`, `data-bind:form.title`). The first tag of
    /// a modifier may be quoted (`data-bind:tags__prop."selected-tags"`).
    Dot(Tok<Dot>),
}

impl Display for HtmlNamePunct {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Self::Colon(_) => f.write_str(":"),
            Self::Hyphen(_) => f.write_str("-"),
            Self::Dot(_) => f.write_str("."),
        }
    }
}

/// A literal in markup position. Only string literals are valid; other literals are
/// reported and kept here as written, and [`HtmlLit::value`] substitutes `""` for them,
/// as Maud does.
#[derive(Debug, Clone)]
pub struct HtmlLit {
    /// The literal. A negative number is one literal made of two source tokens; what stands
    /// between them is only in `text`.
    pub lit: Rust<Lit>,
}

impl HtmlLit {
    /// The text to render: the string's value, or `""` for a non-string literal.
    pub fn value(&self) -> String {
        match &self.lit.node {
            Lit::Str(lit) => lit.value(),
            _ => String::new(),
        }
    }
}

/// A condition in square brackets: `[cond]`.
#[derive(Debug, Clone)]
pub struct Toggler {
    /// The brackets.
    pub bracket: Delim<Bracket>,
    /// The condition (or the option of an optional attribute).
    pub cond: Rust<Expr>,
}

/// `@` followed by a control flow construct.
#[derive(Debug, Clone)]
pub struct ControlFlow<E> {
    /// The `@`.
    pub at: Tok<At>,
    /// The construct after the `@`.
    pub kind: ControlFlowKind<E>,
}

/// The control flow constructs.
#[derive(Debug, Clone)]
pub enum ControlFlowKind<E> {
    /// `@let pattern = expr;`, including the `let` and the `;`.
    Let(Rust<Local>),
    /// `@if`.
    If(IfExpr<E>),
    /// `@for`.
    For(ForExpr<E>),
    /// `@while`.
    While(WhileExpr<E>),
    /// `@match`.
    Match(MatchExpr<E>),
}

/// `@if cond { .. }` with an optional `@else` branch.
#[derive(Debug, Clone)]
pub struct IfExpr<E> {
    /// The `if`.
    pub if_token: Tok<If>,
    /// The condition, `let` patterns included.
    pub cond: Rust<Expr>,
    /// The block taken when the condition holds.
    pub then_branch: Block<E>,
    /// The `@else` branch.
    pub else_branch: Option<ElseBranch<E>>,
}

/// `@else` followed by another `if` or a block.
pub type ElseBranch<E> = (Tok<At>, Tok<Else>, Box<IfOrBlock<E>>);

/// What follows `@else`: another `if` or a block.
#[derive(Debug, Clone)]
pub enum IfOrBlock<E> {
    /// `@else if ..`.
    If(IfExpr<E>),
    /// `@else { .. }`.
    Block(Block<E>),
}

/// `@for pat in expr { .. }`.
#[derive(Debug, Clone)]
pub struct ForExpr<E> {
    /// The `for`.
    pub for_token: Tok<For>,
    /// The loop pattern.
    pub pat: Rust<Pat>,
    /// The `in`.
    pub in_token: Tok<In>,
    /// The iterated expression.
    pub expr: Rust<Expr>,
    /// The loop body.
    pub body: Block<E>,
}

/// `@while cond { .. }`.
#[derive(Debug, Clone)]
pub struct WhileExpr<E> {
    /// The `while`.
    pub while_token: Tok<While>,
    /// The condition, `let` patterns included.
    pub cond: Rust<Expr>,
    /// The loop body.
    pub body: Block<E>,
}

/// `@match expr { arms }`.
#[derive(Debug, Clone)]
pub struct MatchExpr<E> {
    /// The `match`.
    pub match_token: Tok<Match>,
    /// The scrutinee.
    pub expr: Rust<Expr>,
    /// The braces around the arms.
    pub brace: Delim<Brace>,
    /// The arms.
    pub arms: Vec<MatchArm<E>>,
}

/// `pat if guard => markup,` (guard and comma optional).
#[derive(Debug, Clone)]
pub struct MatchArm<E> {
    /// The pattern.
    pub pat: Rust<Pat>,
    /// `if guard`.
    pub guard: Option<(Tok<If>, Rust<Expr>)>,
    /// The `=>`.
    pub fat_arrow: Tok<FatArrow>,
    /// The arm's markup.
    pub body: Markup<E>,
    /// The `,` after the arm.
    pub comma: Option<Tok<Comma>>,
}
