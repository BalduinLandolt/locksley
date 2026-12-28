//! `js!`: the AST, the parser and the semantic check of Locksley's small Datastar
//! expression language.
//!
//! The language is described in <https://balduinlandolt.github.io/locksley/reference/js.html>.
//! The grammar the parser accepts:
//!
//! ```text
//! block      = statement (";" statement)* [";"]   -- `;` is optional after an `if`
//! statement  = "if" value "{" block "}" ["else" ("{" block "}" | if-statement)]
//!            | signal "=" value
//!            | value
//! value      = or ["?" value ":" value]
//! or         = and ("||" and)*
//! and        = compare ("&&" compare)*
//! compare    = unary [("==" | "!=" | "<" | ">" | "<=" | ">=") unary]
//! unary      = "!" unary | postfix
//! postfix    = primary ("." name ["(" [value ("," value)*] ")"])*
//! primary    = "$" name | "$(" expr ")"         -- a signal
//!            | "#" id-name | "# " string | "#(" expr ")"   -- an id
//!            | string | number | "true" | "false" | "null"
//!            | "evt" | "el"                     -- only with a member (the table)
//!            | "@" name "(" .. ")"              -- an action or an app function
//!            | "(" expr ")"                     -- any Rust expression
//!            | rust-chain                       -- `person.id.0`, `POP`, `x.to_string()`
//! id-name    = name ("-" (name | "(" expr ")"))*  -- `page-title`; with a hole `(expr)`
//!                                                 -- an id family, `user-(id)-access`;
//!                                                 -- a `:` ends the name
//! ```
//!
//! `(` `)` are never JavaScript grouping, they are always Rust. A chain that starts with
//! any identifier other than `evt`, `el`, `null` and the reserved words is a Rust value:
//! a path (`a::B`), then field accesses, tuple indexes and calls (`x.y.0`,
//! `date.to_string()`, `f(x)`). Everything outside the grammar is a parse error with a
//! help that names where the code belongs instead.
//!
//! The parser knows syntax only. The tables (`evt` and `el` members, string methods)
//! and the rules that depend on where a block is used (a value attribute takes one
//! value, `@get` states its signal filter) are checked by [`check`], so the formatter
//! can parse blocks that would not compile.

#![expect(
    clippy::large_enum_variant,
    reason = "a tree is built once per block; boxing the `syn` nodes adds only noise"
)]

use proc_macro2::{Span, TokenStream, TokenTree};
use syn::{
    Error, Expr, Ident, Lit, LitFloat, LitInt, LitStr, Token,
    buffer::Cursor,
    ext::IdentExt,
    parenthesized,
    parse::{ParseStream, Parser},
    punctuated::{Pair, Punctuated},
    token::{Brace, Bracket, Paren},
};

use crate::{
    ast::{Delim, ErrorNode, HtmlName, IdName, IdRefItem, IdRefValue, Rust, Tok},
    diagnostic::Diagnostic,
    names::{self, NameKind},
    parse::{DiagnosticParse, js_id},
    walk::{Visit, Walk, span_range},
};

pub use syn::token::{
    AndAnd, At, Colon, Comma, Dollar, Dot, Else, Eq, EqEq, Ge, Gt, If, Le, Lt, Ne, Not, OrOr,
    Question, Semi,
};

/// A `js!` body: statements separated by `;`.
#[derive(Debug, Clone)]
pub struct JsBlock {
    /// The statements, in source order.
    pub stmts: Vec<JsStmtItem>,
}

/// A statement and the `;` after it (absent after the last statement).
#[derive(Debug, Clone)]
pub struct JsStmtItem {
    /// The statement.
    pub stmt: JsStmt,
    /// The `;` after it.
    pub semi: Option<Tok<Semi>>,
}

/// A statement.
#[derive(Debug, Clone)]
pub enum JsStmt {
    /// `if cond { .. } else { .. }`.
    If(JsIf),
    /// `$name = value`.
    Assign {
        /// The assigned signal.
        target: JsSignal,
        /// The `=`.
        eq: Tok<Eq>,
        /// The assigned value.
        value: JsExpr,
    },
    /// A value or a call used as a statement.
    Expr(JsExpr),
    /// Skipped input after a hard error.
    Error(ErrorNode),
}

/// `if cond { .. }` with an optional `else` branch.
#[derive(Debug, Clone)]
pub struct JsIf {
    /// The `if`.
    pub if_token: Tok<If>,
    /// The condition.
    pub cond: JsExpr,
    /// The block taken when the condition holds.
    pub then_branch: JsBraced,
    /// The `else` branch.
    pub else_branch: Option<(Tok<Else>, Box<JsElse>)>,
}

/// What follows `else`: another `if` or a block.
#[derive(Debug, Clone)]
pub enum JsElse {
    /// `else if ..`.
    If(JsIf),
    /// `else { .. }`.
    Block(JsBraced),
}

/// `{ block }`.
#[derive(Debug, Clone)]
pub struct JsBraced {
    /// The braces.
    pub brace: Delim<Brace>,
    /// The statements inside.
    pub block: JsBlock,
}

/// A value.
#[derive(Debug, Clone)]
pub enum JsExpr {
    /// `cond ? a : b`.
    Ternary(Box<JsTernary>),
    /// `a op b`.
    Binary(Box<JsBinary>),
    /// `!a`.
    Not {
        /// The `!`.
        bang: Tok<Not>,
        /// The negated value.
        expr: Box<JsExpr>,
    },
    /// `receiver.member` or `receiver.method(args)`.
    Member(Box<JsMember>),
    /// `$name` or `$(expr)`.
    Signal(JsSignal),
    /// `#name`, `# "name"` or `#(expr)`.
    Id(IdRefItem),
    /// A string, number or boolean literal.
    Lit(Tok<Lit>),
    /// `null`.
    Null(Tok<Ident>),
    /// `evt` or `el`, the receiver of a member from the table.
    Object(Tok<Ident>),
    /// `@name(..)`.
    Call(JsCall),
    /// `(expr)`: any Rust expression.
    Splice {
        /// The parentheses.
        paren: Delim<Paren>,
        /// The Rust expression.
        expr: Rust<Expr>,
    },
    /// A Rust value written as a chain: `person.id.0`, `POP`, `date.to_string()`.
    Rust(Rust<Expr>),
}

/// `cond ? then : otherwise`.
#[derive(Debug, Clone)]
pub struct JsTernary {
    /// The condition.
    pub cond: JsExpr,
    /// The `?`.
    pub question: Tok<Question>,
    /// The value when the condition holds.
    pub then: JsExpr,
    /// The `:`.
    pub colon: Tok<Colon>,
    /// The value otherwise.
    pub otherwise: JsExpr,
}

/// `left op right`.
#[derive(Debug, Clone)]
pub struct JsBinary {
    /// The left operand.
    pub left: JsExpr,
    /// The operator.
    pub op: JsBinOp,
    /// The right operand.
    pub right: JsExpr,
}

/// A binary operator.
#[derive(Debug, Clone)]
pub enum JsBinOp {
    /// `||`.
    Or(Tok<OrOr>),
    /// `&&`.
    And(Tok<AndAnd>),
    /// `==`, rendered `===`.
    Eq(Tok<EqEq>),
    /// `!=`, rendered `!==`.
    Ne(Tok<Ne>),
    /// `<`.
    Lt(Tok<Lt>),
    /// `>`.
    Gt(Tok<Gt>),
    /// `<=`.
    Le(Tok<Le>),
    /// `>=`.
    Ge(Tok<Ge>),
}

impl JsBinOp {
    /// The operator as written in `js!`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Or(_) => "||",
            Self::And(_) => "&&",
            Self::Eq(_) => "==",
            Self::Ne(_) => "!=",
            Self::Lt(_) => "<",
            Self::Gt(_) => ">",
            Self::Le(_) => "<=",
            Self::Ge(_) => ">=",
        }
    }

    /// The span of the operator's first character.
    pub fn span(&self) -> Span {
        match self {
            Self::Or(tok) => tok.token.spans[0],
            Self::And(tok) => tok.token.spans[0],
            Self::Eq(tok) => tok.token.spans[0],
            Self::Ne(tok) => tok.token.spans[0],
            Self::Lt(tok) => tok.token.span,
            Self::Gt(tok) => tok.token.span,
            Self::Le(tok) => tok.token.spans[0],
            Self::Ge(tok) => tok.token.spans[0],
        }
    }
}

/// `receiver.name` or `receiver.name(args)`.
#[derive(Debug, Clone)]
pub struct JsMember {
    /// The value before the `.`.
    pub receiver: JsExpr,
    /// The `.`.
    pub dot: Tok<Dot>,
    /// The member name.
    pub name: Tok<Ident>,
    /// The arguments of a method call; `None` for a property.
    pub args: Option<JsArgs>,
}

/// Values separated by `,`: the arguments of a call.
pub type JsValues = Punctuated<JsExpr, Tok<Comma>>;

/// `(a, b)`: the arguments of a method or an app function.
#[derive(Debug, Clone)]
pub struct JsArgs {
    /// The parentheses.
    pub paren: Delim<Paren>,
    /// The arguments.
    pub args: Punctuated<JsExpr, Tok<Comma>>,
}

/// `$name` or `$(expr)`.
#[derive(Debug, Clone)]
pub struct JsSignal {
    /// The `$`.
    pub dollar: Tok<Dollar>,
    /// What follows the `$`.
    pub target: JsSignalTarget,
}

/// What follows the `$` of a signal.
#[derive(Debug, Clone)]
pub enum JsSignalTarget {
    /// `$name`: the constant `signal::name`.
    Name(Tok<Ident>),
    /// `$(expr)`: a `Signal` value.
    Splice {
        /// The parentheses.
        paren: Delim<Paren>,
        /// The expression that gives the signal.
        expr: Rust<Expr>,
    },
}

/// `@name(..)`: a Datastar backend action or an app function.
#[derive(Debug, Clone)]
pub struct JsCall {
    /// The `@`.
    pub at: Tok<At>,
    /// The action or function name.
    pub name: Tok<Ident>,
    /// The parentheses.
    pub paren: Delim<Paren>,
    /// The arguments.
    pub args: JsCallArgs,
}

/// The arguments of a call.
#[derive(Debug, Clone)]
pub enum JsCallArgs {
    /// `@get(Route)`, `@post(Route, signals = none)`: a backend action ([`BACKEND_ACTIONS`]).
    Backend {
        /// The Rust expression that gives the route.
        route: Rust<Expr>,
        /// `, signals = ..`.
        option: Option<JsSignalsOption>,
    },
    /// `@name(a, b)`: an app function.
    Function(Punctuated<JsExpr, Tok<Comma>>),
}

/// `, signals = all` or `, signals = none` after a route.
#[derive(Debug, Clone)]
pub struct JsSignalsOption {
    /// The `,` after the route.
    pub comma: Tok<Comma>,
    /// `signals`.
    pub key: Tok<Ident>,
    /// The `=`.
    pub eq: Tok<Eq>,
    /// `all` or `none`.
    pub value: Tok<Ident>,
}

/// Datastar's backend actions: `@get(route)` and the like.
pub const BACKEND_ACTIONS: &[&str] = &["get", "post", "put", "patch", "delete"];

/// Datastar's other built-in actions, which `js!` does not support yet.
pub const OTHER_DATASTAR_ACTIONS: &[&str] = &["peek", "setAll", "toggleAll"];

/// JavaScript's globals: reserved in `js!`, where an identifier starts a Rust value.
pub const JS_GLOBALS: &[&str] = &[
    "window",
    "document",
    "Math",
    "history",
    "location",
    "console",
    "setTimeout",
    "setInterval",
    "clearTimeout",
    "JSON",
    "Date",
    "Number",
    "String",
    "Boolean",
    "Object",
    "Array",
    "Promise",
    "fetch",
    "innerWidth",
    "innerHeight",
    "navigator",
    "localStorage",
    "sessionStorage",
    "globalThis",
    "alert",
];

/// JavaScript keywords and operators written as words: not part of `js!`.
const JS_KEYWORDS: &[&str] = &[
    "new",
    "typeof",
    "instanceof",
    "delete",
    "void",
    "in",
    "function",
    "class",
    "this",
    "await",
    "async",
    "yield",
    "var",
    "let",
    "const",
    "return",
    "for",
    "while",
    "do",
    "switch",
    "case",
    "throw",
    "try",
    "catch",
    "undefined",
];

/// JavaScript's reserved words (and the literals) that are not in `JS_KEYWORDS`: part of
/// `js!` (`if`, `null`), or without an error of their own there.
const JS_OTHER_RESERVED: &[&str] = &[
    "break",
    "continue",
    "debugger",
    "default",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "if",
    "implements",
    "import",
    "interface",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "static",
    "super",
    "true",
    "with",
];

/// Whether `word` is reserved in JavaScript (or `undefined`), so it cannot name a signal.
pub fn is_reserved_word(word: &str) -> bool {
    // `async` is an ordinary name in JavaScript.
    (JS_KEYWORDS.contains(&word) && word != "async") || JS_OTHER_RESERVED.contains(&word)
}

/// One member of the table: `evt.key`, `el.focus()`, `.trim()`.
#[derive(Debug)]
pub struct MemberSpec {
    /// The JavaScript name.
    pub name: &'static str,
    /// `None` for a property, `Some(n)` for a method taking `n` arguments.
    pub args: Option<usize>,
}

const fn property(name: &'static str) -> MemberSpec {
    MemberSpec { name, args: None }
}

const fn method(name: &'static str, args: usize) -> MemberSpec {
    MemberSpec {
        name,
        args: Some(args),
    }
}

// Each member is a function of the same name in `evt`, `el` or `string` of the runtime's
// `locksley::js`, whose return type is the member's kind. Keep the three tables in sync
// with the "Members" table of book/src/reference/js.md.

/// The members of `evt`.
pub const EVT_MEMBERS: &[MemberSpec] = &[
    property("key"),
    property("pointerType"),
    property("clientX"),
    property("clientY"),
    property("ctrlKey"),
    property("metaKey"),
    property("shiftKey"),
    property("altKey"),
    property("repeat"),
    property("isComposing"),
    method("preventDefault", 0),
    method("stopPropagation", 0),
];

/// The members of `el`.
pub const EL_MEMBERS: &[MemberSpec] = &[method("focus", 0), method("blur", 0), method("remove", 0)];

/// The string members, on any `Str` value (`$title.trim()`). The kind of the receiver
/// and of the argument is checked by rustc.
pub const STRING_MEMBERS: &[MemberSpec] = &[
    method("trim", 0),
    method("startsWith", 1),
    method("endsWith", 1),
    method("includes", 1),
    property("length"),
];

/// The table for a member of `receiver`: `evt`, `el`, or a string value.
pub fn members_of(receiver: &JsExpr) -> (&'static str, &'static [MemberSpec]) {
    match receiver {
        JsExpr::Object(object) if object.token == "evt" => ("evt", EVT_MEMBERS),
        JsExpr::Object(_) => ("el", EL_MEMBERS),
        _ => ("a string", STRING_MEMBERS),
    }
}

/// The written form of a member: `.key`, `.focus()`, `.startsWith(v)`.
pub fn member_form(spec: &MemberSpec) -> String {
    match spec.args {
        None => format!(".{}", spec.name),
        Some(0) => format!(".{}()", spec.name),
        Some(_) => format!(".{}(v)", spec.name),
    }
}

/// What `js!` has, for the notes of grammar errors.
pub const GRAMMAR_NOTE: &str = "`js!` has signals, literals, `==` `!=` `<` `>` `<=` `>=`, \
     `&&` `||` `!`, `? :`, `if`, assignments, `evt.*`, `el.*`, actions and Rust values";

/// Where code outside the grammar belongs.
const FUNCTION_HELP: &str =
    "compute in a JS function, registered as a Datastar action and called as `@name(..)`";

/// The result of parsing a `js!` body.
#[derive(Debug, Clone)]
pub struct ParsedJs {
    /// The parsed body, complete even when there are errors.
    pub block: JsBlock,
    /// The parse errors.
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses a `js!` body from a token stream (macro mode).
pub fn parse_tokens(tokens: TokenStream) -> ParsedJs {
    let mut diagnostics = Vec::new();
    let result = Parser::parse2(
        |input: ParseStream| JsBlock::diagnostic_parse(input, &mut diagnostics),
        tokens,
    );
    let block = result.unwrap_or_else(|error| {
        diagnostics.extend(Diagnostic::from_syn(error));
        JsBlock { stmts: Vec::new() }
    });
    ParsedJs { block, diagnostics }
}

/// A hard error with a note and helps, in the `help: ` line format that
/// [`Diagnostic::from_syn`] splits.
fn error(span: Span, message: impl AsRef<str>, helps: &[&str]) -> Error {
    let mut text = message.as_ref().to_owned();
    for help in helps {
        text.push_str("\nhelp: ");
        text.push_str(help);
    }
    Error::new(span, text)
}

fn tok<T: syn::parse::Parse>(input: ParseStream) -> syn::Result<Tok<T>> {
    input.parse().map(Tok::new)
}

/// Whether the next tokens are the punctuation `text`, each joined to the next.
fn peek_punct(input: ParseStream, text: &str) -> bool {
    let mut cursor = input.cursor();
    for (index, ch) in text.chars().enumerate() {
        let Some((punct, rest)) = cursor.punct() else {
            return false;
        };
        if punct.as_char() != ch {
            return false;
        }
        if index + 1 < text.len() && punct.spacing() != proc_macro2::Spacing::Joint {
            return false;
        }
        cursor = rest;
    }
    true
}

/// The span of the next token, or of the end of the input.
fn next_span(input: ParseStream) -> Span {
    input.cursor().span()
}

impl DiagnosticParse for JsBlock {
    /// Statements separated by `;`. After a hard error in a statement the parser skips to
    /// the next `;` of this block and keeps the skipped tokens as a [`JsStmt::Error`].
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let mut stmts = Vec::new();
        while !input.is_empty() {
            let fork = input.fork();
            // An `if` ends with its block: the next statement may follow without `;`.
            let parsed = statement(&fork).and_then(|stmt| {
                if fork.is_empty() || fork.peek(Token![;]) || matches!(stmt, JsStmt::If(_)) {
                    Ok(stmt)
                } else {
                    Err(match &stmt {
                        JsStmt::Expr(value) | JsStmt::Assign { value, .. } => {
                            colon_after_id(&fork, value)
                        }
                        _ => None,
                    }
                    .unwrap_or_else(|| unexpected_after_statement(&fork)))
                }
            });
            let stmt = match parsed {
                Ok(stmt) => {
                    syn::parse::discouraged::Speculative::advance_to(input, &fork);
                    stmt
                }
                Err(error) => {
                    diagnostics.extend(Diagnostic::from_syn(error));
                    JsStmt::Error(skip_statement(input, fork.cursor())?)
                }
            };
            let semi = if input.peek(Token![;]) {
                Some(tok(input)?)
            } else {
                None
            };
            stmts.push(JsStmtItem { stmt, semi });
        }
        Ok(Self { stmts })
    }
}

/// Skips the tokens of a failed statement, at least up to `reached`, then on to (not
/// including) the next `;`. Consumes at least one token tree unless the stream is empty.
fn skip_statement(input: ParseStream, reached: Cursor) -> syn::Result<ErrorNode> {
    let mut tokens: Vec<TokenTree> = Vec::new();
    while !input.is_empty() {
        if !tokens.is_empty() && input.cursor() >= reached && input.peek(Token![;]) {
            break;
        }
        tokens.push(input.parse()?);
    }
    Ok(ErrorNode {
        tokens,
        trivia: String::new(),
        text: None,
    })
}

/// The error for an unquoted id with a `:` (`#a:b`), which ends at the `:` in `js!`: the
/// input is at a `:` that no conditional takes, and `value` is what precedes it.
fn colon_after_id(input: ParseStream, value: &JsExpr) -> Option<Error> {
    if !input.peek(Token![:]) {
        return None;
    }
    if let Some(name) = last_id(value) {
        let fork = input.fork();
        fork.parse::<Token![:]>().ok()?;
        let rest = HtmlName::diagnostic_parse(&fork, &mut Vec::new()).ok()?;
        let text = format!("{name}:{rest}");
        return Some(error(
            names::first_span_of_id(name),
            format!("id name `{text}` cannot be checked"),
            &[
                names::ID_RULE_HELP,
                &format!(
                    "for a name outside that rule write `{}` (unchecked)",
                    names::quoted("#", &text)
                ),
            ],
        ));
    }
    // `$open ? #a:b : #c`: the first `:` ended the first branch.
    if let JsExpr::Ternary(ternary) = value
        && last_id(&ternary.then).is_some()
    {
        return Some(error(
            next_span(input),
            "a second `:` in `cond ? a : b`",
            &["an id that contains `:` is written quoted: `# \"a:b\"` (unchecked)"],
        ));
    }
    None
}

/// The name of the id without holes that `value` ends with.
fn last_id(value: &JsExpr) -> Option<&IdName> {
    match value {
        JsExpr::Id(IdRefItem {
            value: IdRefValue::Name(name),
            ..
        }) if !name.has_holes() => Some(name),
        JsExpr::Binary(binary) => last_id(&binary.right),
        JsExpr::Ternary(ternary) => last_id(&ternary.otherwise),
        _ => None,
    }
}

/// The error for a token after a complete statement.
fn unexpected_after_statement(input: ParseStream) -> Error {
    if let Some(error) = forbidden_operator(input) {
        return error;
    }
    if input.peek(Token![=]) && !input.peek(Token![==]) {
        return error(
            next_span(input),
            "only signals can be assigned in `js!`",
            &["write `$name = value`"],
        );
    }
    if input.peek(Brace) {
        return error(
            next_span(input),
            "unexpected `{` in `js!`",
            &[
                "a struct literal is Rust: put it in parentheses, `(Route { id })`",
                "`if` bodies are the only blocks in `js!`",
            ],
        );
    }
    error(
        next_span(input),
        "expected `;` between statements in `js!`",
        &[GRAMMAR_NOTE],
    )
}

/// Parses one statement.
fn statement(input: ParseStream) -> syn::Result<JsStmt> {
    if input.peek(Token![if]) {
        return js_if(input).map(JsStmt::If);
    }
    if input.peek(Token![else]) {
        return Err(error(
            next_span(input),
            "`else` without `if` in `js!`",
            &["write `if cond { .. } else { .. }`"],
        ));
    }
    let value = value(input)?;
    if input.peek(Token![=])
        && !input.peek(Token![==])
        && !input.peek(Token![=>])
        && !peek_punct(input, "==")
    {
        let JsExpr::Signal(target) = value else {
            return Err(error(
                next_span(input),
                "only signals can be assigned in `js!`",
                &["write `$name = value`"],
            ));
        };
        let eq = tok(input)?;
        let value = self::value(input)?;
        return Ok(JsStmt::Assign { target, eq, value });
    }
    Ok(JsStmt::Expr(value))
}

fn js_if(input: ParseStream) -> syn::Result<JsIf> {
    let if_token = tok(input)?;
    let cond = value(input)?;
    if !input.peek(Brace) {
        return Err(colon_after_id(input, &cond).unwrap_or_else(|| {
            error(
                next_span(input),
                "expected `{` after the condition of `if`",
                &["write `if cond { .. }`"],
            )
        }));
    }
    let then_branch = braced(input)?;
    let else_branch = if input.peek(Token![else]) {
        let else_token = tok(input)?;
        let branch = if input.peek(Token![if]) {
            JsElse::If(js_if(input)?)
        } else if input.peek(Brace) {
            JsElse::Block(braced(input)?)
        } else {
            return Err(error(
                next_span(input),
                "expected `{` or `if` after `else`",
                &["write `else { .. }` or `else if cond { .. }`"],
            ));
        };
        Some((else_token, Box::new(branch)))
    } else {
        None
    };
    Ok(JsIf {
        if_token,
        cond,
        then_branch,
        else_branch,
    })
}

/// `{ block }`. Errors inside are recovered there; a hard error that escapes the
/// block's parser is reported by the caller.
fn braced(input: ParseStream) -> syn::Result<JsBraced> {
    let content;
    let brace = syn::braced!(content in input);
    // Inner diagnostics are collected in a separate list and turned into one error, so
    // the statement that holds the `if` is skipped as a whole: its parse runs on a fork
    // and cannot push diagnostics of its own.
    let mut inner = Vec::new();
    let block = JsBlock::diagnostic_parse(&content, &mut inner)?;
    if let Some(error) = combine(inner) {
        return Err(error);
    }
    Ok(JsBraced {
        brace: Delim::new(brace),
        block,
    })
}

/// The diagnostics as one `syn::Error` (with their help lines), or `None`.
fn combine(diagnostics: Vec<Diagnostic>) -> Option<Error> {
    let mut combined: Option<Error> = None;
    for diagnostic in diagnostics {
        let helps: Vec<&str> = diagnostic.help.iter().map(String::as_str).collect();
        let error = error(diagnostic.span, &diagnostic.message, &helps);
        match &mut combined {
            Some(combined) => combined.combine(error),
            None => combined = Some(error),
        }
    }
    combined
}

/// A value: `or ["?" value ":" value]`.
pub(crate) fn value(input: ParseStream) -> syn::Result<JsExpr> {
    let cond = or(input)?;
    if peek_punct(input, "??") {
        return Err(operator_error(input, "??"));
    }
    if peek_punct(input, "?.") {
        return Err(operator_error(input, "?."));
    }
    if !input.peek(Token![?]) {
        return Ok(cond);
    }
    let question = tok(input)?;
    let then = value(input)?;
    if !input.peek(Token![:]) || input.peek(Token![::]) {
        return Err(error(
            next_span(input),
            "expected `:` in `cond ? a : b`",
            &["`? :` needs both branches: `cond ? a : b`"],
        ));
    }
    let colon = tok(input)?;
    let otherwise = value(input)?;
    Ok(JsExpr::Ternary(Box::new(JsTernary {
        cond,
        question,
        then,
        colon,
        otherwise,
    })))
}

fn or(input: ParseStream) -> syn::Result<JsExpr> {
    let mut left = and(input)?;
    while input.peek(Token![||]) {
        let op = JsBinOp::Or(tok(input)?);
        let right = and(input)?;
        left = JsExpr::Binary(Box::new(JsBinary { left, op, right }));
    }
    Ok(left)
}

fn and(input: ParseStream) -> syn::Result<JsExpr> {
    let mut left = compare(input)?;
    while input.peek(Token![&&]) {
        let op = JsBinOp::And(tok(input)?);
        let right = compare(input)?;
        left = JsExpr::Binary(Box::new(JsBinary { left, op, right }));
    }
    Ok(left)
}

/// The comparison operator next in the input, parsed, or `None`.
fn compare_op(input: ParseStream) -> syn::Result<Option<JsBinOp>> {
    if peek_punct(input, "===") || peek_punct(input, "!==") {
        let (written, fix) = if input.peek(Token![==]) {
            ("===", "==")
        } else {
            ("!==", "!=")
        };
        return Err(error(
            next_span(input),
            format!("write `{fix}`: `js!` always renders `{written}`"),
            &[&format!("`{fix}` compares strictly, as `{written}` does")],
        ));
    }
    if input.peek(Token![==]) {
        return Ok(Some(JsBinOp::Eq(tok(input)?)));
    }
    if input.peek(Token![!=]) {
        return Ok(Some(JsBinOp::Ne(tok(input)?)));
    }
    if input.peek(Token![<<]) || input.peek(Token![>>]) || input.peek(Token![<-]) {
        return Ok(None);
    }
    if input.peek(Token![<=]) {
        return Ok(Some(JsBinOp::Le(tok(input)?)));
    }
    if input.peek(Token![>=]) {
        return Ok(Some(JsBinOp::Ge(tok(input)?)));
    }
    if input.peek(Token![<]) {
        return Ok(Some(JsBinOp::Lt(tok(input)?)));
    }
    if input.peek(Token![>]) {
        return Ok(Some(JsBinOp::Gt(tok(input)?)));
    }
    Ok(None)
}

fn compare(input: ParseStream) -> syn::Result<JsExpr> {
    let left = unary(input)?;
    let Some(op) = compare_op(input)? else {
        return Ok(left);
    };
    let right = unary(input)?;
    let span = next_span(input);
    if compare_op(input)?.is_some() {
        return Err(error(
            span,
            "comparisons in `js!` do not chain",
            &["combine them with `&&`: `a < b && b < c`"],
        ));
    }
    Ok(JsExpr::Binary(Box::new(JsBinary { left, op, right })))
}

fn unary(input: ParseStream) -> syn::Result<JsExpr> {
    if input.peek(Token![!]) && !input.peek(Token![!=]) {
        let bang = tok(input)?;
        let expr = unary(input)?;
        return Ok(JsExpr::Not {
            bang,
            expr: Box::new(expr),
        });
    }
    let primary = primary(input)?;
    postfix(input, primary)
}

/// `.name` and `.name(args)` after a JavaScript primary. Rust chains take their own
/// members.
fn postfix(input: ParseStream, mut expr: JsExpr) -> syn::Result<JsExpr> {
    loop {
        if input.peek(Token![.]) && input.peek2(Ident::peek_any) {
            let dot = tok(input)?;
            let name = Tok::new(input.call(Ident::parse_any)?);
            let args = if input.peek(Paren) {
                Some(args(input)?)
            } else {
                None
            };
            expr = JsExpr::Member(Box::new(JsMember {
                receiver: expr,
                dot,
                name,
                args,
            }));
        } else if input.peek(Bracket) {
            return Err(error(
                next_span(input),
                "indexing is not part of `js!`",
                &[FUNCTION_HELP],
            ));
        } else if let JsExpr::Object(_) = &expr
            && input.peek(Paren)
        {
            return Err(error(next_span(input), "expected `.member`", &[]));
        } else {
            return Ok(expr);
        }
    }
}

/// `(a, b)`: values separated by `,`.
fn args(input: ParseStream) -> syn::Result<JsArgs> {
    let content;
    let paren = parenthesized!(content in input);
    Ok(JsArgs {
        paren: Delim::new(paren),
        args: values(&content)?,
    })
}

/// Values separated by `,` (a trailing `,` allowed), to the end of `input`.
fn values(input: ParseStream) -> syn::Result<Punctuated<JsExpr, Tok<Comma>>> {
    let mut list = Punctuated::new();
    while !input.is_empty() {
        let item = value(input)?;
        if !input.is_empty() && !input.peek(Token![,]) {
            return Err(colon_after_id(input, &item).unwrap_or_else(|| unexpected_in_value(input)));
        }
        list.push_value(item);
        if input.is_empty() {
            break;
        }
        list.push_punct(tok(input)?);
    }
    Ok(list)
}

/// The error for a token where a value ends but something else follows.
fn unexpected_in_value(input: ParseStream) -> Error {
    forbidden_operator(input)
        .unwrap_or_else(|| error(next_span(input), "expected `,` or `)`", &[GRAMMAR_NOTE]))
}

fn primary(input: ParseStream) -> syn::Result<JsExpr> {
    if let Some(error) = forbidden_operator(input) {
        return Err(error);
    }
    if input.peek(Token![$]) {
        return signal(input).map(JsExpr::Signal);
    }
    if input.peek(Token![#]) {
        return id(input).map(JsExpr::Id);
    }
    if input.peek(Token![@]) {
        return call(input).map(JsExpr::Call);
    }
    if input.peek(Lit) {
        return literal(input);
    }
    if input.peek(Paren) {
        let content;
        let paren = parenthesized!(content in input);
        if content.is_empty() {
            return Err(error(
                paren.span.join(),
                "`()` is not a value in `js!`",
                &["`(expr)` splices a Rust expression"],
            ));
        }
        let expr: Expr = content.parse()?;
        if !content.is_empty() {
            return Err(content.error("unexpected token, expected `)`"));
        }
        if input.peek(Token![=>]) {
            return Err(operator_error(input, "=>"));
        }
        return Ok(JsExpr::Splice {
            paren: Delim::new(paren),
            expr: Rust::new(expr),
        });
    }
    if input.peek(Ident::peek_any) {
        let ident = input.fork().call(Ident::parse_any)?;
        let word = ident.to_string();
        match word.as_str() {
            "evt" | "el" => {
                let object = Tok::new(input.call(Ident::parse_any)?);
                if !input.peek(Token![.]) {
                    return Err(error(
                        ident.span(),
                        format!("`{word}` needs a member in `js!`"),
                        &[&format!(
                            "the members are {}",
                            members_list(if word == "evt" {
                                EVT_MEMBERS
                            } else {
                                EL_MEMBERS
                            })
                        )],
                    ));
                }
                return Ok(JsExpr::Object(object));
            }
            "null" => return Ok(JsExpr::Null(Tok::new(input.call(Ident::parse_any)?))),
            "if" => {
                return Err(error(
                    ident.span(),
                    "`if` is a statement, not a value",
                    &["choose a value with `cond ? a : b`"],
                ));
            }
            _ => {}
        }
        if JS_KEYWORDS.contains(&word.as_str()) {
            return Err(keyword_error(&ident));
        }
        if JS_GLOBALS.contains(&word.as_str()) {
            return Err(error(
                ident.span(),
                format!("`{word}` is JavaScript's global, not available in `js!`"),
                &[
                    FUNCTION_HELP,
                    "an identifier in `js!` starts a Rust value; JavaScript globals are reserved",
                ],
            ));
        }
        return rust_chain(input).map(JsExpr::Rust);
    }
    if input.peek(Bracket) {
        return Err(error(
            next_span(input),
            "arrays are not part of `js!`",
            &[FUNCTION_HELP],
        ));
    }
    if input.peek(Brace) {
        return Err(error(
            next_span(input),
            "objects are not part of `js!`",
            &[FUNCTION_HELP],
        ));
    }
    if input.peek(syn::Lifetime) {
        return Err(error(
            next_span(input),
            "strings in `js!` are written in double quotes",
            &["write `\"text\"`"],
        ));
    }
    if input.is_empty() {
        return Err(input.error(format!("expected a value\nhelp: {GRAMMAR_NOTE}")));
    }
    Err(error(next_span(input), "expected a value", &[GRAMMAR_NOTE]))
}

/// The members of a table for help texts: `.key`, `.focus()`.
fn members_list(members: &[MemberSpec]) -> String {
    members
        .iter()
        .map(|spec| format!("`{}`", member_form(spec)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn keyword_error(ident: &Ident) -> Error {
    let word = ident.to_string();
    match word.as_str() {
        "undefined" => error(
            ident.span(),
            "`undefined` is not part of `js!`",
            &["write `null`, or compare with a value of the signal's kind (`$x != \"\"`)"],
        ),
        "let" | "const" | "var" => error(
            ident.span(),
            format!("`{word}` is not part of `js!`"),
            &[
                "build a value in Rust (`let x = js!{ .. };`) and use `x` in `js!`",
                FUNCTION_HELP,
            ],
        ),
        _ => error(
            ident.span(),
            format!("`{word}` is not part of `js!`"),
            &[GRAMMAR_NOTE, FUNCTION_HELP],
        ),
    }
}

/// An error for an operator outside the grammar at the start of `input`, if there is
/// one.
fn forbidden_operator(input: ParseStream) -> Option<Error> {
    if peek_punct(input, "===") || peek_punct(input, "!==") {
        return compare_op(input).err();
    }
    // Longest first. A diagnostic covers the first character (stable proc macros cannot
    // join spans).
    for op in [
        "**=", "<<=", ">>=", "=>", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
        "**", "<<", ">>", "??", "?.", "->",
    ] {
        if peek_punct(input, op) {
            return Some(operator_error(input, op));
        }
    }
    // A negative number: `js!` has no unary minus, Rust has.
    if input.peek(Token![-]) && (input.peek2(LitInt) || input.peek2(LitFloat)) {
        return Some(error(
            next_span(input),
            "`-` is not part of `js!`",
            &["write a negative number in Rust: `(-1)`"],
        ));
    }
    for op in ["+", "-", "*", "%", "&", "|", "^", "~", ","] {
        if peek_punct(input, op) && !(op == "&" && input.peek(Token![&&])) {
            if op == "|" && input.peek(Token![||]) {
                continue;
            }
            return Some(operator_error(input, op));
        }
    }
    if input.peek(Token![/]) {
        return Some(error(
            next_span(input),
            "regular expressions are not part of `js!`",
            &[
                "`/` is division or a regex in JavaScript; neither is in `js!`",
                FUNCTION_HELP,
            ],
        ));
    }
    None
}

/// The error for the operator `op` at the start of `input`.
fn operator_error(input: ParseStream, op: &str) -> Error {
    let span = next_span(input);
    match op {
        "=>" => error(
            span,
            "`=>` is not part of `js!`",
            &[
                GRAMMAR_NOTE,
                "functions belong in a JS file: write one, register it as a Datastar action \
                 and call it as `@name(..)`",
            ],
        ),
        "+" => error(
            span,
            "`+` is not part of `js!`",
            &[
                GRAMMAR_NOTE,
                FUNCTION_HELP,
                "or compute in Rust and splice the result: `(offset + 8)`; text built in \
                 Rust stays a JSON string: `(format!(\"Kopie: {}\", title))`",
            ],
        ),
        "," => error(
            span,
            "`,` is not part of `js!` outside a call's arguments",
            &["separate statements with `;`"],
        ),
        "??" | "?." => error(
            span,
            format!("`{op}` is not part of `js!`"),
            &[
                "signals always have a value of their kind; compare with `==` and `!=`",
                FUNCTION_HELP,
            ],
        ),
        _ => error(
            span,
            format!("`{op}` is not part of `js!`"),
            &[
                GRAMMAR_NOTE,
                FUNCTION_HELP,
                "or compute in Rust and splice the result: `(a - b)`",
            ],
        ),
    }
}

fn signal(input: ParseStream) -> syn::Result<JsSignal> {
    let dollar = tok(input)?;
    let target = if input.peek(Paren) {
        let content;
        let paren = parenthesized!(content in input);
        let expr: Expr = content.parse()?;
        if !content.is_empty() {
            return Err(content.error("unexpected token, expected `)`"));
        }
        JsSignalTarget::Splice {
            paren: Delim::new(paren),
            expr: Rust::new(expr),
        }
    } else if input.peek(Ident::peek_any) {
        JsSignalTarget::Name(Tok::new(input.call(Ident::parse_any)?))
    } else {
        return Err(error(
            next_span(input),
            "expected a signal name after `$`",
            &["write `$name` or `$(signal_value)`"],
        ));
    };
    Ok(JsSignal { dollar, target })
}

fn id(input: ParseStream) -> syn::Result<IdRefItem> {
    if !(input.peek2(Ident::peek_any) || input.peek2(LitStr) || input.peek2(Paren)) {
        return Err(error(
            next_span(input),
            "expected an id after `#`",
            &["write `#name`, `# \"name\"` or `#(expr)`"],
        ));
    }
    let mut diagnostics = Vec::new();
    let item = js_id(input, &mut diagnostics)?;
    match combine(diagnostics) {
        Some(error) => Err(error),
        None => Ok(item),
    }
}

/// The largest integer a JavaScript number holds exactly: 2^53.
const MAX_SAFE_INTEGER: u64 = 1 << 53;

fn literal(input: ParseStream) -> syn::Result<JsExpr> {
    let lit: Lit = input.parse()?;
    let problem = match &lit {
        Lit::Str(lit) if !lit.suffix().is_empty() => Some("a string literal takes no suffix"),
        Lit::Int(lit) if !lit.suffix().is_empty() => Some("write the number without a suffix"),
        Lit::Float(lit) if !lit.suffix().is_empty() => Some("write the number without a suffix"),
        Lit::Str(_) | Lit::Int(_) | Lit::Float(_) | Lit::Bool(_) => None,
        Lit::Char(_) => Some("strings in `js!` are written in double quotes"),
        _ => Some("`js!` has string, number and boolean literals"),
    };
    if let Some(problem) = problem {
        return Err(error(lit.span(), problem, &[]));
    }
    if let Lit::Int(int) = &lit
        && int
            .base10_parse::<u64>()
            .map_or(true, |value| value > MAX_SAFE_INTEGER)
    {
        return Err(error(
            lit.span(),
            format!("`{int}` is larger than a JavaScript number holds exactly (2^53)"),
            &["pass a larger value as a string, or compute it in a JS function"],
        ));
    }
    if let Lit::Float(float) = &lit
        && !float
            .base10_parse::<f64>()
            .is_ok_and(|value| value.is_finite())
    {
        return Err(error(
            lit.span(),
            format!("`{float}` is not a finite JavaScript number"),
            &["write a number JavaScript can hold, or compute it in a JS function"],
        ));
    }
    Ok(JsExpr::Lit(Tok::new(lit)))
}

fn call(input: ParseStream) -> syn::Result<JsCall> {
    let at = tok(input)?;
    if !input.peek(Ident::peek_any) {
        return Err(error(
            next_span(input),
            "expected an action name after `@`",
            &["write `@post(Route)` or `@name(args)`"],
        ));
    }
    let name: Tok<Ident> = Tok::new(input.call(Ident::parse_any)?);
    if !input.peek(Paren) {
        return Err(error(
            next_span(input),
            format!("expected `(` after `@{}`", name.token),
            &["actions are called: `@name(..)`"],
        ));
    }
    let content;
    let paren = parenthesized!(content in input);
    let word = name.token.to_string();
    let args = if BACKEND_ACTIONS.contains(&word.as_str()) {
        backend_args(&content, &word, paren.span.join())?
    } else {
        JsCallArgs::Function(values(&content)?)
    };
    Ok(JsCall {
        at,
        name,
        paren: Delim::new(paren),
        args,
    })
}

/// `Route` or `Route, signals = all|none`.
fn backend_args(input: ParseStream, action: &str, span: Span) -> syn::Result<JsCallArgs> {
    if input.is_empty() {
        return Err(error(
            span,
            format!("`@{action}` takes a typed route"),
            &[&format!("write `@{action}(Route {{ .. }})`")],
        ));
    }
    let route: Expr = input.parse()?;
    let option = if input.peek(Token![,]) {
        let comma = tok(input)?;
        if input.is_empty() {
            return Err(error(
                span,
                "expected `signals = all` or `signals = none` after `,`",
                &[],
            ));
        }
        let key: Tok<Ident> = Tok::new(input.call(Ident::parse_any)?);
        let eq: Tok<Eq> = tok(input)?;
        let value: Tok<Ident> = Tok::new(input.call(Ident::parse_any)?);
        Some(JsSignalsOption {
            comma,
            key,
            eq,
            value,
        })
    } else {
        None
    };
    if !input.is_empty() {
        return Err(input.error(format!(
            "unexpected token in `@{action}(..)`\nhelp: write `@{action}(Route)` or \
             `@{action}(Route, signals = none)`"
        )));
    }
    Ok(JsCallArgs::Backend {
        route: Rust::new(route),
        option,
    })
}

/// A Rust value written as a chain: a path, then `.field`, `.0`, `.method(..)` and
/// calls `(..)`. The tokens are parsed as a Rust expression.
fn rust_chain(input: ParseStream) -> syn::Result<Rust<Expr>> {
    let start = input.cursor();
    input.parse::<syn::ExprPath>()?;
    loop {
        if input.peek(Token![.]) && input.peek2(Ident::peek_any) {
            input.parse::<Token![.]>()?;
            input.call(Ident::parse_any)?;
            if input.peek(Token![::]) {
                input.parse::<Token![::]>()?;
                input.parse::<syn::AngleBracketedGenericArguments>()?;
            }
            if input.peek(Paren) {
                input.parse::<proc_macro2::Group>()?;
            }
        } else if input.peek(Token![.]) && (input.peek2(LitInt) || input.peek2(LitFloat)) {
            input.parse::<Token![.]>()?;
            input.parse::<Lit>()?;
        } else if input.peek(Paren) {
            input.parse::<proc_macro2::Group>()?;
        } else if input.peek(Token![!]) && !input.peek(Token![!=]) {
            return Err(error(
                next_span(input),
                "a macro call in `js!` goes in parentheses",
                &["write `(format!(..))`"],
            ));
        } else {
            break;
        }
    }
    let end = input.cursor();
    let mut tokens = TokenStream::new();
    let mut cursor = start;
    while cursor < end {
        let Some((tree, next)) = cursor.token_tree() else {
            break;
        };
        tokens.extend([tree]);
        cursor = next;
    }
    let expr: Expr = syn::parse2(tokens)?;
    Ok(Rust::new(expr))
}

impl Walk for JsBlock {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        for item in &mut self.stmts {
            item.stmt.walk(visit);
            item.semi.walk(visit);
        }
    }
}

impl Walk for JsStmt {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::If(js_if) => js_if.walk(visit),
            Self::Assign { target, eq, value } => {
                target.walk(visit);
                eq.walk(visit);
                value.walk(visit);
            }
            Self::Expr(expr) => expr.walk(visit),
            Self::Error(error) => error.walk(visit),
        }
    }
}

impl Walk for JsIf {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.if_token.walk(visit);
        self.cond.walk(visit);
        self.then_branch.walk(visit);
        if let Some((else_token, branch)) = &mut self.else_branch {
            else_token.walk(visit);
            match &mut **branch {
                JsElse::If(js_if) => js_if.walk(visit),
                JsElse::Block(block) => block.walk(visit),
            }
        }
    }
}

impl Walk for JsBraced {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        crate::walk::open(&mut self.brace, visit);
        self.block.walk(visit);
        crate::walk::close(&mut self.brace, visit);
    }
}

impl Walk for JsExpr {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::Ternary(ternary) => {
                ternary.cond.walk(visit);
                ternary.question.walk(visit);
                ternary.then.walk(visit);
                ternary.colon.walk(visit);
                ternary.otherwise.walk(visit);
            }
            Self::Binary(binary) => {
                binary.left.walk(visit);
                binary.op.walk(visit);
                binary.right.walk(visit);
            }
            Self::Not { bang, expr } => {
                bang.walk(visit);
                expr.walk(visit);
            }
            Self::Member(member) => {
                member.receiver.walk(visit);
                member.dot.walk(visit);
                member.name.walk(visit);
                member.args.walk(visit);
            }
            Self::Signal(signal) => signal.walk(visit),
            Self::Id(item) => item.walk(visit),
            Self::Lit(lit) => lit.walk(visit),
            Self::Null(ident) | Self::Object(ident) => ident.walk(visit),
            Self::Call(call) => call.walk(visit),
            Self::Splice { paren, expr } => {
                crate::walk::open(paren, visit);
                expr.walk(visit);
                crate::walk::close(paren, visit);
            }
            Self::Rust(expr) => expr.walk(visit),
        }
    }
}

impl Walk for JsBinOp {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::Or(tok) => tok.walk(visit),
            Self::And(tok) => tok.walk(visit),
            Self::Eq(tok) => tok.walk(visit),
            Self::Ne(tok) => tok.walk(visit),
            Self::Lt(tok) => tok.walk(visit),
            Self::Gt(tok) => tok.walk(visit),
            Self::Le(tok) => tok.walk(visit),
            Self::Ge(tok) => tok.walk(visit),
        }
    }
}

impl Walk for JsArgs {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        crate::walk::open(&mut self.paren, visit);
        walk_values(&mut self.args, visit);
        crate::walk::close(&mut self.paren, visit);
    }
}

fn walk_values(values: &mut Punctuated<JsExpr, Tok<Comma>>, visit: &mut Visit<'_>) {
    for pair in values.pairs_mut() {
        match pair {
            Pair::Punctuated(value, comma) => {
                value.walk(visit);
                comma.walk(visit);
            }
            Pair::End(value) => value.walk(visit),
        }
    }
}

impl Walk for JsSignal {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.dollar.walk(visit);
        match &mut self.target {
            JsSignalTarget::Name(name) => name.walk(visit),
            JsSignalTarget::Splice { paren, expr } => {
                crate::walk::open(paren, visit);
                expr.walk(visit);
                crate::walk::close(paren, visit);
            }
        }
    }
}

impl Walk for JsCall {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.at.walk(visit);
        self.name.walk(visit);
        crate::walk::open(&mut self.paren, visit);
        match &mut self.args {
            JsCallArgs::Backend { route, option } => {
                route.walk(visit);
                if let Some(option) = option {
                    option.comma.walk(visit);
                    option.key.walk(visit);
                    option.eq.walk(visit);
                    option.value.walk(visit);
                }
            }
            JsCallArgs::Function(values) => walk_values(values, visit),
        }
        crate::walk::close(&mut self.paren, visit);
    }
}

/// Where a `js!` block is used, which decides what it may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsMode {
    /// The standalone macro: a single value is a value, anything else statements.
    Standalone,
    /// A statement attribute (`data-on:*`, `data-init`, ...): statements; a Rust value
    /// in statement position must be a statement (`Js<Stmts>`).
    Statements,
    /// A value attribute (`data-show`, `data-text`, ...): exactly one value.
    Value,
}

/// Whether a block is a single value (one statement that is a value, no `;`): the
/// standalone macro then expands to the value's kind.
pub fn is_single_value(block: &JsBlock) -> bool {
    matches!(
        block.stmts.as_slice(),
        [JsStmtItem {
            stmt: JsStmt::Expr(_),
            semi: None,
        }]
    )
}

/// Checks a parsed `js!` body: the member tables, the backend action options, ids, and
/// the rules of the `mode`. `attribute` names the attribute for messages in
/// [`JsMode::Value`] (`data-show`).
pub fn check(block: &JsBlock, mode: JsMode, attribute: &str) -> Vec<Diagnostic> {
    let mut checker = JsChecker {
        diagnostics: Vec::new(),
    };
    if block.stmts.is_empty() {
        // Reported by the caller, which has the span of the braces.
    } else if mode == JsMode::Value
        && !is_single_value(block)
        // A statement that did not parse is reported already; the block is not
        // reported again as statements.
        && !block
            .stmts
            .iter()
            .any(|item| matches!(item.stmt, JsStmt::Error(_)))
    {
        let mut block = block.clone();
        if let Some((start, end)) = span_range(&mut block) {
            checker.diagnostics.push(
                Diagnostic::spanning(
                    start,
                    end,
                    format!("`{attribute}` takes one value, not statements"),
                )
                .help(
                    "statements (`if`, `;`, assignments) belong in `data-on:*`, `data-init` \
                     and the other attributes that run code",
                )
                .help("choose a value with `cond ? a : b`"),
            );
        }
    }
    let statements = match mode {
        JsMode::Statements => true,
        JsMode::Standalone => !is_single_value(block),
        JsMode::Value => false,
    };
    checker.block(block, statements);
    checker.diagnostics
}

struct JsChecker {
    diagnostics: Vec<Diagnostic>,
}

fn on<T: Walk + Clone>(node: &T, message: impl Into<String>) -> Option<Diagnostic> {
    let mut node = node.clone();
    span_range(&mut node).map(|(start, end)| Diagnostic::spanning(start, end, message))
}

/// Whether a value used as a statement does nothing: a literal, `null`, a signal, an id,
/// an operator expression or a property. Calls, methods and Rust values (typed by
/// rustc) are statements.
fn is_inert(expr: &JsExpr) -> bool {
    match expr {
        JsExpr::Lit(_)
        | JsExpr::Null(_)
        | JsExpr::Signal(_)
        | JsExpr::Id(_)
        | JsExpr::Binary(_)
        | JsExpr::Not { .. }
        | JsExpr::Ternary(_) => true,
        JsExpr::Member(member) => member.args.is_none(),
        JsExpr::Object(_) | JsExpr::Call(_) | JsExpr::Splice { .. } | JsExpr::Rust(_) => false,
    }
}

impl JsChecker {
    /// The statements of a block; `statements` is false where the block is one value
    /// (a value attribute, a standalone `js!` of one value).
    fn block(&mut self, block: &JsBlock, statements: bool) {
        for item in &block.stmts {
            match &item.stmt {
                JsStmt::If(js_if) => self.js_if(js_if),
                JsStmt::Assign { target, value, .. } => {
                    self.signal(target);
                    self.expr(value);
                }
                JsStmt::Expr(expr) => {
                    if statements
                        && is_inert(expr)
                        && let Some(diagnostic) = on(expr, "a value is not a statement in `js!`")
                    {
                        self.diagnostics.push(
                            diagnostic
                                .help(
                                    "statements are assignments (`$x = ..`), `if`, actions \
                                     (`@post(..)`, `@name(..)`), the methods of `evt` and `el`, \
                                     and `Js<Stmts>` values built in Rust",
                                )
                                .help(
                                    "compute values where they are used, as in `if $a == 1 { .. }`",
                                ),
                        );
                    }
                    self.expr(expr);
                }
                JsStmt::Error(_) => {}
            }
        }
    }

    /// A body of `if` or `else`: at least one statement.
    fn body(&mut self, braced: &JsBraced, what: &str, help: &str) {
        if braced.block.stmts.is_empty() {
            self.diagnostics.push(
                Diagnostic::spanning(
                    braced.brace.token.span.open(),
                    braced.brace.token.span.close(),
                    format!("an empty `{what}` body in `js!`"),
                )
                .help(help),
            );
        }
        self.block(&braced.block, true);
    }

    fn js_if(&mut self, js_if: &JsIf) {
        self.expr(&js_if.cond);
        self.body(
            &js_if.then_branch,
            "if",
            "write at least one statement, or leave out the `if`",
        );
        if let Some((_, branch)) = &js_if.else_branch {
            match &**branch {
                JsElse::If(js_if) => self.js_if(js_if),
                JsElse::Block(braced) => {
                    self.body(
                        braced,
                        "else",
                        "write at least one statement, or leave out `else {}`",
                    );
                }
            }
        }
    }

    fn signal(&mut self, signal: &JsSignal) {
        if let JsSignalTarget::Name(name) = &signal.target {
            let text = name.token.to_string();
            if text.contains("__") {
                self.diagnostics.push(
                    Diagnostic::new(
                        name.token.span(),
                        format!("signal names cannot contain `__`: `{text}`"),
                    )
                    .help("Datastar reads `__` as the start of a modifier"),
                );
            }
        }
    }

    fn expr(&mut self, expr: &JsExpr) {
        match expr {
            JsExpr::Ternary(ternary) => {
                self.expr(&ternary.cond);
                self.expr(&ternary.then);
                self.expr(&ternary.otherwise);
            }
            JsExpr::Binary(binary) => {
                self.expr(&binary.left);
                self.expr(&binary.right);
            }
            JsExpr::Not { expr, .. } => self.expr(expr),
            JsExpr::Member(member) => self.member(member),
            JsExpr::Signal(signal) => self.signal(signal),
            JsExpr::Id(item) => self.id(item),
            JsExpr::Object(object) => {
                let word = object.token.to_string();
                let (_, members) = members_of(expr);
                self.diagnostics.push(
                    Diagnostic::new(
                        object.token.span(),
                        format!("`{word}` needs a member in `js!`"),
                    )
                    .help(format!("the members are {}", members_list(members))),
                );
            }
            JsExpr::Call(call) => self.call(call),
            JsExpr::Lit(_) | JsExpr::Null(_) | JsExpr::Splice { .. } | JsExpr::Rust(_) => {}
        }
    }

    fn member(&mut self, member: &JsMember) {
        // The receiver: `evt` and `el` are only receivers.
        if !matches!(member.receiver, JsExpr::Object(_)) {
            self.expr(&member.receiver);
        }
        if let Some(args) = &member.args {
            for arg in &args.args {
                self.expr(arg);
            }
        }
        let (owner, members) = members_of(&member.receiver);
        let name = member.name.token.to_string();
        let written = match &member.args {
            Some(args) if args.args.is_empty() => format!(".{name}()"),
            Some(_) => format!(".{name}(..)"),
            None => format!(".{name}"),
        };
        let Some(spec) = members.iter().find(|spec| spec.name == name) else {
            let diagnostic = Diagnostic::new(
                member.name.token.span(),
                format!("`{written}` is not in `js!`'s table for {owner}"),
            )
            .help(format!("the members are {}", members_list(members)))
            .help(FUNCTION_HELP);
            self.diagnostics.push(diagnostic);
            return;
        };
        let given = member.args.as_ref().map(|args| args.args.len());
        if given != spec.args {
            let form = member_form(spec);
            let message = match (spec.args, given) {
                (None, Some(_)) => format!("`.{name}` is a property, not a method"),
                (Some(_), None) => format!("`.{name}` is a method: call it"),
                _ => format!(
                    "`.{name}` takes {} argument{}",
                    spec.args.unwrap_or_default(),
                    if spec.args == Some(1) { "" } else { "s" }
                ),
            };
            self.diagnostics.push(
                Diagnostic::new(member.name.token.span(), message).help(format!("write `{form}`")),
            );
        }
    }

    fn id(&mut self, item: &IdRefItem) {
        if let IdRefValue::Name(name) = &item.value {
            let Some(plain) = name.plain() else {
                self.diagnostics.extend(crate::check::family_diagnostic(
                    name,
                    crate::check::Form::Prefix("#"),
                ));
                return;
            };
            match names::classify(&plain) {
                NameKind::Checked(_) | NameKind::Quoted => {}
                NameKind::Uncheckable(text) | NameKind::Mixed(text) => {
                    let diagnostic = on(&plain, format!("id name `{text}` cannot be checked")).map(
                        |diagnostic| {
                            diagnostic.help(names::ID_RULE_HELP).help(format!(
                                "for a name outside that rule write `{}` (unchecked)",
                                names::quoted("#", &text)
                            ))
                        },
                    );
                    self.diagnostics.extend(diagnostic);
                }
            }
        }
    }

    fn call(&mut self, call: &JsCall) {
        let name = call.name.token.to_string();
        match &call.args {
            JsCallArgs::Backend { option, .. } => {
                if let Some(option) = option {
                    let key = option.key.token.to_string();
                    let value = option.value.token.to_string();
                    if key != "signals" || !matches!(value.as_str(), "all" | "none") {
                        let mut option = option.clone();
                        let range = {
                            let mut first = option.key.clone();
                            let start = span_range(&mut first).map(|(start, _)| start);
                            let end = span_range(&mut option.value).map(|(_, end)| end);
                            start.zip(end)
                        };
                        if let Some((start, end)) = range {
                            self.diagnostics.push(
                                Diagnostic::spanning(
                                    start,
                                    end,
                                    format!("`@{name}` takes `signals = all` or `signals = none`"),
                                )
                                .help(
                                    "`all` sends every signal (Datastar's default), `none` \
                                     sends none",
                                ),
                            );
                        }
                    }
                } else if name == "get" {
                    self.diagnostics.push(
                        Diagnostic::new(
                            call.name.token.span(),
                            "`@get` states which signals it sends",
                        )
                        .help("write `@get(Route, signals = none)` or `@get(Route, signals = all)`")
                        .help(
                            "Datastar puts a GET's signals into the query string, which ends up \
                             in server and proxy access logs",
                        ),
                    );
                }
            }
            JsCallArgs::Function(args) => {
                if OTHER_DATASTAR_ACTIONS.contains(&name.as_str()) {
                    self.diagnostics.push(
                        Diagnostic::new(
                            call.name.token.span(),
                            format!("`@{name}` is not supported in `js!` yet"),
                        )
                        .help(FUNCTION_HELP),
                    );
                }
                for arg in args {
                    self.expr(arg);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> ParsedJs {
        parse_tokens(source.parse().expect("lexes"))
    }

    fn messages(source: &str) -> Vec<String> {
        let parsed = parse(source);
        let mut all: Vec<String> = parsed
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.clone())
            .collect();
        all.extend(
            check(&parsed.block, JsMode::Standalone, "")
                .into_iter()
                .map(|diagnostic| diagnostic.message),
        );
        all
    }

    #[test]
    fn reserved_words() {
        for word in ["typeof", "undefined", "static", "null"] {
            assert!(is_reserved_word(word), "{word}");
        }
        for word in ["async", "title", "window"] {
            assert!(!is_reserved_word(word), "{word}");
        }
    }

    #[test]
    fn valid_bodies_have_no_diagnostics() {
        for source in [
            "$pop == POP",
            "$pop = $pop == name ? \"\" : name",
            "if $pop == POP { $pop = \"\" } else { @get(NotificationsPanel, signals = none) }",
            "if evt.key == \"Enter\" { create }",
            "$new_title.trim() == \"\" || $new_list == 0",
            "all && $new_deadline != date.to_string()",
            "if evt.key == \"Escape\" { if $pop == POP_TASK_MENU { @focusId($menu_from) }; $pop = \"\" }",
            "@post(TaskStatus { id: task, status: next.into() })",
            "$menu_x = @anchorLeft(); $menu_y = @anchorBelow();",
            "!$open && $(input.signal) != #notif-bell",
            "#(row) == # \"x\"",
            "el.focus(); evt.preventDefault()",
            "$count >= 3 && $count < 10 && $flag == true && $x != null",
            "(format!(\"{a}\")) == person.id.0",
            "$s.startsWith(\"x\") && $s.length > 0",
            "if a { b } else if c { d } else { e }",
            "x.y::<u8>(1).0",
            "#user-(user)-access == $menu_from",
            "@focusId(#row-(level.key())-(task))",
            "$pop == # a-(1)-(2)",
            "$open ? #row : #other",
            "$open?#row:#other",
            "$open ? #row-(task) : #row-(task)-more",
            "$a ? $b ? #x : #y : #z",
            "$open ? # \"a:b\" : # \"c:d\"",
            "@focusId($open ? #row : #other)",
            "$open ? # \"row\" : \"\"",
        ] {
            assert_eq!(messages(source), Vec::<String>::new(), "{source}");
        }
    }

    #[test]
    fn errors() {
        for (source, expected) in [
            ("$a === 1", "write `==`: `js!` always renders `===`"),
            ("$a !== 1", "write `!=`: `js!` always renders `!==`"),
            ("$a + 1", "`+` is not part of `js!`"),
            ("$a = (x) => 1", "`=>` is not part of `js!`"),
            ("new Date()", "`new` is not part of `js!`"),
            ("$a == /x/", "regular expressions are not part of `js!`"),
            (
                "document.title",
                "`document` is JavaScript's global, not available in `js!`",
            ),
            ("evt.foo", "`.foo` is not in `js!`'s table for evt"),
            ("el.focus", "`.focus` is a method: call it"),
            ("$a == 1 == 2", "comparisons in `js!` do not chain"),
            ("@get(X)", "`@get` states which signals it sends"),
            (
                "@post(X, signals = some)",
                "`@post` takes `signals = all` or `signals = none`",
            ),
            ("$a ?? 1", "`??` is not part of `js!`"),
            ("x = 1", "only signals can be assigned in `js!`"),
            ("$a $b", "expected `;` between statements in `js!`"),
            ("'c'", "strings in `js!` are written in double quotes"),
            (
                "format!(\"x\")",
                "a macro call in `js!` goes in parentheses",
            ),
            ("$a__b = 1", "signal names cannot contain `__`: `a__b`"),
            ("$a == -1", "`-` is not part of `js!`"),
            (
                "$a == 9007199254740993",
                "`9007199254740993` is larger than a JavaScript number holds exactly (2^53)",
            ),
            ("if $a {}", "an empty `if` body in `js!`"),
            ("if $a { $b = 1 } else {}", "an empty `else` body in `js!`"),
            ("$a == 1; $b = 2", "a value is not a statement in `js!`"),
            ("if $a { \"x\" }", "a value is not a statement in `js!`"),
            ("el.focus(); evt.key", "a value is not a statement in `js!`"),
            (
                "#task-() == $a",
                "a hole holds a value: write an expression in the parentheses",
            ),
            (
                "# \"x\"-(1) == $a",
                "a quoted id is unchecked and has no holes",
            ),
            (
                "#Task-(1) == $a",
                "id family name `Task-(1)` cannot be checked",
            ),
            ("#a:b", "id name `a:b` cannot be checked"),
            ("#a::b", "id name `a::b` cannot be checked"),
            ("$x = #a:b-c", "id name `a:b-c` cannot be checked"),
            ("@focusId(#a:b)", "id name `a:b` cannot be checked"),
            (
                "if $x == #a:b { el.focus() }",
                "id name `a:b` cannot be checked",
            ),
            ("$open ? #a : #b:c", "id name `b:c` cannot be checked"),
            ("$open ? #a:b : #c", "a second `:` in `cond ? a : b`"),
            ("$a : $b", "expected `;` between statements in `js!`"),
            ("@focusId(a : 1)", "expected `,` or `)`"),
            (
                "$open ? #row-",
                "unexpected end of input, expected a name or a hole `(expr)` after the `-` of an id",
            ),
            (
                "$open ? #row- : #other",
                "expected a name or a hole `(expr)` after the `-` of an id",
            ),
            ("$open ? #row", "expected `:` in `cond ? a : b`"),
            ("$open ? #row::x", "expected `:` in `cond ? a : b`"),
        ] {
            let found = messages(source);
            assert!(
                found.iter().any(|message| message == expected),
                "{source}: {found:?}"
            );
        }
    }

    #[test]
    fn a_colon_ends_an_id_name() {
        let parsed = parse("$open ? #row-(task) : #other");
        let [item] = parsed.block.stmts.as_slice() else {
            panic!("one statement");
        };
        let JsStmt::Expr(JsExpr::Ternary(ternary)) = &item.stmt else {
            panic!("a conditional: {:?}", item.stmt);
        };
        let name = |expr: &JsExpr| match expr {
            JsExpr::Id(IdRefItem {
                value: IdRefValue::Name(name),
                ..
            }) => name.to_string(),
            other => panic!("an id: {other:?}"),
        };
        assert_eq!(name(&ternary.then), "row-(task)");
        assert_eq!(name(&ternary.otherwise), "other");
    }

    #[test]
    fn recovery_keeps_the_other_statements() {
        let parsed = parse("$a = 1; $b + 2; $c = 3");
        assert_eq!(parsed.diagnostics.len(), 1);
        assert_eq!(parsed.block.stmts.len(), 3);
        assert!(matches!(parsed.block.stmts[1].stmt, JsStmt::Error(_)));
        assert!(matches!(parsed.block.stmts[2].stmt, JsStmt::Assign { .. }));
    }

    #[test]
    fn value_mode_takes_one_value() {
        let parsed = parse("$a = 1");
        let found = check(&parsed.block, JsMode::Value, "data-show");
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].message,
            "`data-show` takes one value, not statements"
        );
        let parsed = parse("$a == 1");
        assert!(check(&parsed.block, JsMode::Value, "data-show").is_empty());
    }
}
