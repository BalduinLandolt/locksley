//! `js!`: the AST, the parser and the semantic check of Locksley's small Datastar
//! expression language.
//!
//! The language is described in <https://balduinlandolt.github.io/locksley/reference/js.html>.
//! The grammar the parser accepts:
//!
//! ```text
//! block      = statement (";" statement)* [";"]   -- `;` is optional after an `if`
//!            | filter
//! filter     = part ["," part] [","] [";"]
//! part       = ("include" | "exclude") "=" (signals | value)
//! statement  = "if" value "{" block "}" ["else" ("{" block "}" | if-statement)]
//!            | signal "=" value
//!            | value
//! value      = or ["?" value ":" value]
//! or         = and ("||" and)*
//! and        = compare ("&&" compare)*
//! compare    = unary [("==" | "!=" | "<" | ">" | "<=" | ">=") unary]
//! unary      = "!" unary | postfix
//! postfix    = primary ("." name ["(" [value ("," value)*] ")"])*
//! primary    = signal
//!            | "#" id-name | "# " string | "#(" expr ")"   -- an id
//!            | string | number | "true" | "false" | "null"
//!            | "evt" | "el"                     -- only with a member (the table)
//!            | "@" name "(" [value ("," value)*] ")"           -- an app function
//!            | "@" action "(" expr ("," option)* ")"         -- a backend action, its route
//!            | "(" expr ")"                     -- any Rust expression
//!            | rust-chain                       -- `person.id.0`, `POP`, `x.to_string()`
//! option     = name ["=" (data | signals)]     -- `form`, `retry = never`
//! signals    = "[" [signal ("," signal)* [","]] "]"  -- for `signals` and a filter
//! signal     = "$" name | "$(" expr ")"
//! data       = object | value                  -- an object only for `payload`, `headers`
//! object     = "{" [field ("," field)* [","]] "}"
//! field      = (name | string) ":" data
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
//! value, `@get` states what it sends) are checked by [`check`], so the formatter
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
    parse::{Parse, ParseStream},
    punctuated::{Pair, Punctuated},
    token::{Brace, Bracket, Paren},
};

use crate::{
    ast::{Delim, ErrorNode, HtmlName, IdName, IdRefItem, IdRefValue, Rust, Tok},
    check::{SuffixWord, name_suffix, string_suffix},
    diagnostic::Diagnostic,
    names::{self, NameKind},
    parse::{DiagnosticParse, js_id, parse_recovering, rust_code, tokens_between},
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
    /// `include = [$a], exclude = "pattern"`: valid only as a whole block.
    Filter(JsFilter),
    /// Skipped input after a hard error.
    Error(ErrorNode),
}

/// `include = [$a], exclude = "pattern"`: which signals an attribute shows or watches.
/// [`filter_parts`] gives its meaning.
#[derive(Debug, Clone)]
pub struct JsFilter {
    /// The parts.
    pub parts: Punctuated<JsFilterPart, Tok<Comma>>,
}

/// `include = value` or `exclude = value`.
#[derive(Debug, Clone)]
pub struct JsFilterPart {
    /// `include` or `exclude`.
    pub key: Tok<Ident>,
    /// The `=`.
    pub eq: Tok<Eq>,
    /// What the part names.
    pub value: JsFilterValue,
}

/// The value of a part of a filter.
#[derive(Debug, Clone)]
pub enum JsFilterValue {
    /// `[$a, $b]`.
    Signals(JsSignalList),
    /// A regular expression: a string.
    Pattern(JsExpr),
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
    /// `@get(Route)`, `@post(Route, form, retry = never)`: a backend action
    /// ([`BACKEND_ACTIONS`]).
    Backend {
        /// The Rust expression that gives the route.
        route: Rust<Expr>,
        /// The options after the route; [`backend_options`] gives their meaning.
        options: Vec<JsBackendOption>,
    },
    /// `@name(a, b)`: an app function.
    Function(Punctuated<JsExpr, Tok<Comma>>),
}

/// `, name` or `, name = value` after a route.
#[derive(Debug, Clone)]
pub struct JsBackendOption {
    /// The `,` before the option.
    pub comma: Tok<Comma>,
    /// The option's name.
    pub key: Tok<Ident>,
    /// The `=` and the value.
    pub value: Option<(Tok<Eq>, JsBackendValue)>,
}

/// The value of an option of a backend action.
#[derive(Debug, Clone)]
pub enum JsBackendValue {
    /// A value or an object.
    Data(JsData),
    /// `[$a, $b]`, only for `signals`.
    Signals(JsSignalList),
}

impl JsBackendValue {
    /// The value or object, or `None` for a list of signals.
    pub fn as_data(&self) -> Option<&JsData> {
        match self {
            Self::Data(data) => Some(data),
            Self::Signals(_) => None,
        }
    }
}

/// `[$a, $(expr)]`.
#[derive(Debug, Clone)]
pub struct JsSignalList {
    /// The brackets.
    pub bracket: Delim<Bracket>,
    /// The signals.
    pub signals: Punctuated<JsSignal, Tok<Comma>>,
}

/// The value of an option or of an object's field.
///
/// An object is no [`JsExpr`], so it cannot stand in a comparison, an assignment or an app
/// function's arguments.
#[derive(Debug, Clone)]
pub enum JsData {
    /// A value of `js!`.
    Value(JsExpr),
    /// `{ name: value }`.
    Object(JsObject),
}

impl JsData {
    /// The value, or `None` for an object.
    pub fn as_value(&self) -> Option<&JsExpr> {
        match self {
            Self::Value(value) => Some(value),
            Self::Object(_) => None,
        }
    }
}

/// `{ title: $title, "X-Name": 1 }`.
#[derive(Debug, Clone)]
pub struct JsObject {
    /// The braces.
    pub brace: Delim<Brace>,
    /// The fields.
    pub fields: Punctuated<JsField, Tok<Comma>>,
}

/// `name: value` in an object.
#[derive(Debug, Clone)]
pub struct JsField {
    /// The name.
    pub name: JsFieldName,
    /// The `:`.
    pub colon: Tok<Colon>,
    /// The value.
    pub value: JsData,
}

/// The name of an object's field.
#[derive(Debug, Clone)]
pub enum JsFieldName {
    /// `title`.
    Ident(Tok<Ident>),
    /// `"X-Name"`.
    Str(Tok<LitStr>),
}

impl JsFieldName {
    /// The name without quotes or `r#`.
    pub fn text(&self) -> String {
        match self {
            Self::Ident(name) => name.token.unraw().to_string(),
            Self::Str(name) => name.token.value(),
        }
    }

    /// The span of the name.
    pub fn span(&self) -> Span {
        match self {
            Self::Ident(name) => name.token.span(),
            Self::Str(name) => name.token.span(),
        }
    }
}

/// Datastar's backend actions: `@get(route)` and the like.
pub const BACKEND_ACTIONS: &[&str] = &["get", "post", "put", "patch", "query", "delete"];

/// The help that lists what [`backend_options`] accepts.
const BACKEND_OPTIONS_HELP: &str = "the options are `signals = all|none|[$name]`, `form`, `form = #id`, \
     `payload = value`, `headers = { \"X-Name\": value }`, \
     `requestCancellation = auto|cleanup|disabled`, `retry = auto|error|always|never`, \
     with a `Bool` `openWhenHidden`, and with a number `retryInterval`, `retryScaler`, \
     `retryMaxWait` and `retryMaxCount`";

/// The headers Datastar sets, which describe what it sends and can read. Compared without
/// regard to case: the browser joins two spellings of a name into one value.
pub const DATASTAR_HEADERS: &[&str] = &[
    "Accept",
    "Content-Type",
    "Datastar-Request",
    "Last-Event-ID",
];

/// The headers a browser drops from a page's request without an error, with every name that
/// starts with `Proxy-` or `Sec-`: <https://fetch.spec.whatwg.org/#forbidden-request-header>.
/// `User-Agent` is allowed there, but Chromium drops it.
const FORBIDDEN_HEADERS: &[&str] = &[
    "Accept-Charset",
    "Accept-Encoding",
    "Access-Control-Request-Headers",
    "Access-Control-Request-Method",
    "Connection",
    "Content-Length",
    "Cookie",
    "Cookie2",
    "Date",
    "DNT",
    "Expect",
    "Host",
    "Keep-Alive",
    "Origin",
    "Referer",
    "Set-Cookie",
    "TE",
    "Trailer",
    "Transfer-Encoding",
    "Upgrade",
    "User-Agent",
    "Via",
];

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
    let (result, mut diagnostics) = parse_recovering::<JsBlock>(tokens);
    let block = result.unwrap_or_else(|error| {
        diagnostics.extend(Diagnostic::from_syn(error));
        JsBlock { stmts: Vec::new() }
    });
    ParsedJs { block, diagnostics }
}

/// The error of a standalone `js!` without content.
pub fn empty_block(span: Span) -> Diagnostic {
    Diagnostic::new(span, "an empty `js!{}`").help("write a value or statements")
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

const FILTER_HELP: &str = "a filter is `include = [$name]`, `exclude = [$name]` or both, \
     separated by `,`; a regular expression is a string: `include = r\"^user\\.\"`";

/// Whether the next tokens are `include =` or `exclude =`.
fn peek_filter_part(input: ParseStream) -> bool {
    let mut cursor = input.cursor();
    if let Some((name, rest)) = cursor.ident()
        && (name == "include" || name == "exclude")
    {
        cursor = rest;
        return cursor.punct().is_some_and(|(punct, rest)| {
            punct.as_char() == '='
                && !(punct.spacing() == proc_macro2::Spacing::Joint
                    && rest
                        .punct()
                        .is_some_and(|(next, _)| matches!(next.as_char(), '=' | '>')))
        });
    }
    false
}

fn filter(input: ParseStream) -> syn::Result<JsFilter> {
    let mut parts = Punctuated::new();
    while parts.is_empty() || !(input.is_empty() || input.peek(Token![;])) {
        if !peek_filter_part(input) {
            return Err(error(
                next_span(input),
                "expected `include = ..` or `exclude = ..` after `,`",
                &[FILTER_HELP],
            ));
        }
        let key: Tok<Ident> = tok(input)?;
        let eq = tok(input)?;
        let value = if input.peek(Bracket) {
            JsFilterValue::Signals(signal_list(input, &key.token)?)
        } else if input.peek(Token![/]) {
            return Err(error(
                next_span(input),
                "a regular expression in a filter is a string",
                &["write it without the slashes: `include = r\"^user\\.\"`"],
            ));
        } else {
            JsFilterValue::Pattern(value(input)?)
        };
        parts.push_value(JsFilterPart { key, eq, value });
        if !input.peek(Token![,]) {
            break;
        }
        parts.push_punct(tok(input)?);
    }
    if input.is_empty() || input.peek(Token![;]) {
        return Ok(JsFilter { parts });
    }
    let last = parts.last().and_then(|part| match &part.value {
        JsFilterValue::Pattern(value) => colon_after_id(input, value),
        JsFilterValue::Signals(_) => None,
    });
    Err(last
        .or_else(|| forbidden_operator(input))
        .unwrap_or_else(|| {
            error(
                next_span(input),
                "expected `,` or the end of the filter",
                &[FILTER_HELP],
            )
        }))
}

/// Parses one statement.
fn statement(input: ParseStream) -> syn::Result<JsStmt> {
    if peek_filter_part(input) {
        return filter(input).map(JsStmt::Filter);
    }
    // Datastar's own form of a filter.
    if let Some((content, ..)) = input.cursor().group(proc_macro2::Delimiter::Brace)
        && let Some((name, _)) = content.ident()
        && (name == "include" || name == "exclude")
    {
        return Err(error(
            next_span(input),
            "a filter in `js!` is not an object",
            &[FILTER_HELP],
        ));
    }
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
            let misspelled = input.peek2(Bracket)
                && word(&value)
                    .is_some_and(|name| name.starts_with("incl") || name.starts_with("excl"));
            let help = if misspelled {
                FILTER_HELP
            } else {
                "write `$name = value`"
            };
            return Err(error(
                next_span(input),
                "only signals can be assigned in `js!`",
                &[help],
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

/// The diagnostic as a `syn::Error` with its help lines.
fn diagnostic_error(diagnostic: &Diagnostic) -> Error {
    let helps: Vec<&str> = diagnostic.help.iter().map(String::as_str).collect();
    error(diagnostic.span, &diagnostic.message, &helps)
}

/// The diagnostics as one `syn::Error` (with their help lines), or `None`.
fn combine(diagnostics: Vec<Diagnostic>) -> Option<Error> {
    let mut combined: Option<Error> = None;
    for diagnostic in diagnostics {
        let error = diagnostic_error(&diagnostic);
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
        let expr = rust_code(&content, Expr::parse)?;
        if !content.is_empty() {
            return Err(content.error("unexpected token, expected `)`"));
        }
        if input.peek(Token![=>]) {
            return Err(operator_error(input, "=>"));
        }
        return Ok(JsExpr::Splice {
            paren: Delim::new(paren),
            expr,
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
            &[
                "in a `payload`, write a Rust value as `locksley::json(&value)`",
                FUNCTION_HELP,
            ],
        ));
    }
    if input.peek(Brace) {
        return Err(error(
            next_span(input),
            "objects are not part of `js!`",
            &[
                "an object is the whole value of the option `payload` or `headers`, or of a field \
                 in it: choose inside it, `{ a: $x ? 1 : 2 }`",
                FUNCTION_HELP,
            ],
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
        let expr = rust_code(&content, Expr::parse)?;
        if !content.is_empty() {
            return Err(content.error("unexpected token, expected `)`"));
        }
        JsSignalTarget::Splice {
            paren: Delim::new(paren),
            expr,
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

/// `Route` and the options after it: `Route, form, retry = never`.
fn backend_args(input: ParseStream, action: &str, span: Span) -> syn::Result<JsCallArgs> {
    if input.is_empty() {
        return Err(error(
            span,
            format!("`@{action}` takes a typed route"),
            &[&format!("write `@{action}(Route {{ .. }})`")],
        ));
    }
    let route = rust_code(input, Expr::parse)?;
    let mut options = Vec::new();
    while input.peek(Token![,]) {
        let comma = tok(input)?;
        if !input.peek(Ident::peek_any) {
            let span = if input.is_empty() {
                span
            } else {
                next_span(input)
            };
            return Err(error(
                span,
                format!("expected an option of `@{action}` after `,`"),
                &[BACKEND_OPTIONS_HELP],
            ));
        }
        let key = Tok::new(input.call(Ident::parse_any)?);
        let value = if input.peek(Token![=]) && !input.peek(Token![==]) {
            let eq = tok(input)?;
            if (key.token == "retryInterval" || key.token == "retryMaxWait")
                && let Ok(lit) = input.fork().parse::<Lit>()
                && matches!(lit.suffix(), "s" | "ms")
            {
                return Err(error(
                    lit.span(),
                    "write the number without a suffix",
                    &["the time is in milliseconds: `2_000` is two seconds"],
                ));
            }
            // `backend_options` reports a list of signals for another option.
            let value = if input.peek(Bracket)
                && (key.token == "signals"
                    || signal_list(&input.fork(), &key.token)
                        .is_ok_and(|list| !list.signals.is_empty()))
            {
                JsBackendValue::Signals(signal_list(input, &key.token)?)
            } else {
                JsBackendValue::Data(data(input)?)
            };
            Some((eq, value))
        } else {
            None
        };
        options.push(JsBackendOption { comma, key, value });
    }
    if !input.is_empty() {
        let last = options
            .last()
            .and_then(|option| option.value.as_ref()?.1.as_data()?.as_value());
        return Err(last
            .and_then(|value| colon_after_id(input, value))
            .or_else(|| forbidden_operator(input))
            .unwrap_or_else(|| {
                let help = if input.peek(Token![:]) {
                    "an option is written `name = value`"
                } else {
                    BACKEND_OPTIONS_HELP
                };
                error(
                    next_span(input),
                    format!("unexpected token in `@{action}(..)`"),
                    &[help],
                )
            }));
    }
    Ok(JsCallArgs::Backend { route, options })
}

/// The list after `key =`: `signals` of a backend action, or a part of a filter.
fn signal_list(input: ParseStream, key: &Ident) -> syn::Result<JsSignalList> {
    let not_whole = if key == "include" || key == "exclude" {
        "the list names whole signals; name a value inside one with a regular expression: \
         `r\"^user\\.name$\"`"
    } else {
        "the list names whole signals; `payload = { name: value }` sends values"
    };
    let content;
    let bracket = syn::bracketed!(content in input);
    let mut signals = Punctuated::new();
    while !content.is_empty() {
        if !content.peek(Token![$]) {
            return Err(error(
                next_span(&content),
                "expected a signal in the list",
                &[&format!("write `{key} = [$name, $other]`")],
            ));
        }
        signals.push_value(signal(&content)?);
        if !content.is_empty() {
            if !content.peek(Token![,]) {
                return Err(error(
                    next_span(&content),
                    "expected `,` or `]`",
                    &[not_whole],
                ));
            }
            signals.push_punct(tok(&content)?);
        }
    }
    Ok(JsSignalList {
        bracket: Delim::new(bracket),
        signals,
    })
}

fn data(input: ParseStream) -> syn::Result<JsData> {
    if input.peek(Brace) {
        object(input).map(JsData::Object)
    } else {
        value(input).map(JsData::Value)
    }
}

fn object(input: ParseStream) -> syn::Result<JsObject> {
    let content;
    let brace = syn::braced!(content in input);
    let mut fields = Punctuated::new();
    while !content.is_empty() {
        let name = if content.peek(LitStr) {
            JsFieldName::Str(tok(&content)?)
        } else if content.peek(Ident::peek_any) {
            JsFieldName::Ident(Tok::new(content.call(Ident::parse_any)?))
        } else {
            return Err(error(
                next_span(&content),
                "expected a name in the object",
                &["write `{ name: value }` or `{ \"any name\": value }`"],
            ));
        };
        if !content.peek(Token![:]) || content.peek(Token![::]) {
            let help = if content.peek(Token![-]) {
                "a name with a `-` is written in quotes: `{ \"X-Name\": value }`"
            } else {
                "write `{ name: value }`"
            };
            return Err(error(
                if content.is_empty() {
                    name.span()
                } else {
                    next_span(&content)
                },
                format!("expected `:` after the name `{}`", name.text()),
                &[help],
            ));
        }
        let colon = tok(&content)?;
        let value = data(&content)?;
        if !content.is_empty() && !content.peek(Token![,]) {
            return Err(value
                .as_value()
                .and_then(|value| colon_after_id(&content, value))
                .or_else(|| forbidden_operator(&content))
                .unwrap_or_else(|| {
                    error(next_span(&content), "expected `,` or `}`", &[GRAMMAR_NOTE])
                }));
        }
        fields.push_value(JsField { name, colon, value });
        if !content.is_empty() {
            fields.push_punct(tok(&content)?);
        }
    }
    Ok(JsObject {
        brace: Delim::new(brace),
        fields,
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
    let expr: Expr = syn::parse2(tokens_between(start, input.cursor()))?;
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
            Self::Filter(filter) => filter.walk(visit),
            Self::Error(error) => error.walk(visit),
        }
    }
}

impl Walk for JsFilter {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        for mut pair in self.parts.pairs_mut() {
            pair.value_mut().walk(visit);
            if let Some(comma) = pair.punct_mut() {
                comma.walk(visit);
            }
        }
    }
}

impl Walk for JsFilterPart {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        self.key.walk(visit);
        self.eq.walk(visit);
        match &mut self.value {
            JsFilterValue::Signals(list) => list.walk(visit),
            JsFilterValue::Pattern(value) => value.walk(visit),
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
            JsCallArgs::Backend { route, options } => {
                route.walk(visit);
                for option in options {
                    option.comma.walk(visit);
                    option.key.walk(visit);
                    if let Some((eq, value)) = &mut option.value {
                        eq.walk(visit);
                        value.walk(visit);
                    }
                }
            }
            JsCallArgs::Function(values) => walk_values(values, visit),
        }
        crate::walk::close(&mut self.paren, visit);
    }
}

impl Walk for JsBackendValue {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::Data(data) => data.walk(visit),
            Self::Signals(list) => list.walk(visit),
        }
    }
}

impl Walk for JsSignalList {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        crate::walk::open(&mut self.bracket, visit);
        for mut pair in self.signals.pairs_mut() {
            pair.value_mut().walk(visit);
            if let Some(comma) = pair.punct_mut() {
                comma.walk(visit);
            }
        }
        crate::walk::close(&mut self.bracket, visit);
    }
}

impl Walk for JsData {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::Value(value) => value.walk(visit),
            Self::Object(object) => object.walk(visit),
        }
    }
}

impl Walk for JsObject {
    fn walk(&mut self, visit: &mut Visit<'_>) {
        crate::walk::open(&mut self.brace, visit);
        for mut pair in self.fields.pairs_mut() {
            let field = pair.value_mut();
            match &mut field.name {
                JsFieldName::Ident(name) => name.walk(visit),
                JsFieldName::Str(name) => name.walk(visit),
            }
            field.colon.walk(visit);
            field.value.walk(visit);
            if let Some(comma) = pair.punct_mut() {
                comma.walk(visit);
            }
        }
        crate::walk::close(&mut self.brace, visit);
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
    /// `data-json-signals` and `data-on-signal-patch-filter`: a filter, or a Rust value that
    /// is one.
    Filter,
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

/// The filter that a block is, if it is one and nothing else.
pub fn single_filter(block: &JsBlock) -> Option<&JsFilter> {
    match block.stmts.as_slice() {
        [
            JsStmtItem {
                stmt: JsStmt::Filter(filter),
                ..
            },
        ] => Some(filter),
        _ => None,
    }
}

/// Whether a block is one Rust value, which in [`JsMode::Filter`] may be a filter.
pub fn is_rust_value(block: &JsBlock) -> bool {
    matches!(
        block.stmts.as_slice(),
        [JsStmtItem {
            stmt: JsStmt::Expr(JsExpr::Rust(_) | JsExpr::Splice { .. }),
            ..
        }]
    )
}

/// Checks a parsed `js!` body: the member tables, the backend action options, ids, string
/// suffixes, and the rules of the `mode`.
///
/// `attribute` names the attribute for messages in [`JsMode::Value`] (`data-show`) and
/// [`JsMode::Filter`].
pub fn check(block: &JsBlock, mode: JsMode, attribute: &str) -> Vec<Diagnostic> {
    let mut checker = JsChecker {
        diagnostics: Vec::new(),
    };
    let has_error = block
        .stmts
        .iter()
        .any(|item| matches!(item.stmt, JsStmt::Error(_)));
    match (single_filter(block), mode) {
        (Some(filter), JsMode::Filter | JsMode::Standalone) => {
            checker.filter(filter);
            return checker.diagnostics;
        }
        (Some(filter), JsMode::Value) => {
            checker.diagnostics.extend(
                on(filter, format!("`{attribute}` takes a value, not a filter"))
                    .map(|diagnostic| diagnostic.help(FILTER_PLACE)),
            );
            return checker.diagnostics;
        }
        (None, JsMode::Filter) if !is_rust_value(block) => {
            if !has_error {
                checker.diagnostics.extend(
                    on(block, format!("`{attribute}` takes one filter"))
                        .map(|diagnostic| diagnostic.help(FILTER_HELP)),
                );
            }
            return checker.diagnostics;
        }
        _ => {}
    }
    if block.stmts.is_empty() {
        // Reported by the caller, which has the span of the braces.
    } else if mode == JsMode::Value
        && !is_single_value(block)
        // A statement that did not parse is reported already; the block is not
        // reported again as statements.
        && !has_error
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
        JsMode::Value | JsMode::Filter => false,
    };
    checker.block(block, statements);
    checker.diagnostics
}

const FILTER_PLACE: &str = "a filter is the whole value of `data-json-signals` or \
     `data-on-signal-patch-filter`";

/// What a filter says, from [`filter_parts`].
#[derive(Debug, Clone, Copy, Default)]
pub struct FilterParts<'a> {
    /// `include`: Datastar's default is every signal, also local ones.
    pub include: Option<&'a JsFilterValue>,
    /// `exclude`: Datastar's default is none.
    pub exclude: Option<&'a JsFilterValue>,
}

/// What the parts of a filter say.
///
/// # Errors
///
/// A part given twice, and a value that is not a list of signals or a regular expression.
pub fn filter_parts(filter: &JsFilter) -> Result<FilterParts<'_>, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut found = FilterParts::default();
    for part in &filter.parts {
        let key = &part.key.token;
        let slot = if key == "include" {
            &mut found.include
        } else {
            &mut found.exclude
        };
        if slot.is_some() {
            diagnostics.push(Diagnostic::new(
                key.span(),
                format!("`{key}` is given twice"),
            ));
            continue;
        }
        *slot = Some(&part.value);
        let JsFilterValue::Pattern(value) = &part.value else {
            continue;
        };
        match value {
            JsExpr::Rust(_) | JsExpr::Splice { .. } => {}
            JsExpr::Lit(Tok {
                token: Lit::Str(pattern),
                ..
            }) => {
                if is_delimited(&pattern.value()) {
                    diagnostics.push(
                        Diagnostic::new(
                            pattern.span(),
                            "a regular expression in a filter is written without slashes and flags",
                        )
                        .help(
                            "write the pattern without the slashes, `\"^name$\"`; flags are not \
                             supported",
                        )
                        .help(
                            "if the slashes are meant as text, write the string in parentheses: \
                             `(\"/api/v\")`",
                        ),
                    );
                }
            }
            value => diagnostics.extend(
                on(
                    value,
                    format!("`{key}` takes a list of signals or a regular expression"),
                )
                .map(|diagnostic| diagnostic.help(FILTER_HELP)),
            ),
        }
    }
    if diagnostics.is_empty() {
        Ok(found)
    } else {
        Err(diagnostics)
    }
}

/// Whether a pattern has the shape of a JavaScript literal, `/pattern/` or `/pattern/flags`.
fn is_delimited(pattern: &str) -> bool {
    pattern
        .strip_prefix('/')
        .and_then(|rest| rest.rsplit_once('/'))
        .is_some_and(|(_, flags)| flags.chars().all(|flag| flag.is_ascii_alphabetic()))
}

/// What the options of a backend action say, from [`backend_options`].
#[derive(Debug, Clone, Copy)]
pub struct BackendOptions<'a> {
    /// What the request sends.
    pub send: BackendSend<'a>,
    /// `headers`: the headers added to Datastar's own.
    pub headers: Option<&'a JsObject>,
    /// `openWhenHidden`: whether the request goes on in a hidden tab.
    pub open_when_hidden: Option<&'a JsExpr>,
    /// Which running requests Datastar aborts.
    pub cancellation: BackendCancellation,
    /// When Datastar repeats the request.
    pub retry: BackendRetry,
    /// `retryInterval`: the wait before the first repeat, in milliseconds.
    pub retry_interval: Option<&'a JsExpr>,
    /// `retryScaler`: what each wait is multiplied by.
    pub retry_scaler: Option<&'a JsExpr>,
    /// `retryMaxWait`: the longest wait, in milliseconds.
    pub retry_max_wait: Option<&'a JsExpr>,
    /// `retryMaxCount`: the number of repeats.
    pub retry_max_count: Option<&'a JsExpr>,
}

/// What a backend action sends.
#[derive(Debug, Clone, Copy)]
pub enum BackendSend<'a> {
    /// Every signal but the local ones, `$_name` (Datastar's default).
    AllSignals,
    /// `signals = none`, or an empty list.
    NoSignals,
    /// `signals = [$a, $b]`: these, also local ones.
    Signals(&'a JsSignalList),
    /// `form` (the form around the element) or `form = #id`.
    Form(Option<&'a IdRefItem>),
    /// `payload = value`, in place of the signals.
    Payload(&'a JsData),
}

/// Which running requests Datastar aborts for a backend action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendCancellation {
    /// `requestCancellation = auto`: one with the same action and URL (Datastar's default).
    Auto,
    /// `requestCancellation = cleanup`: also when the element goes away or its attribute sends
    /// another request with the same action.
    Cleanup,
    /// `requestCancellation = disabled`: none.
    Disabled,
}

/// When Datastar repeats a backend action's request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendRetry {
    /// `retry = auto`: after a network error (Datastar's default).
    Auto,
    /// `retry = error`: after a network error and a 4xx or 5xx answer.
    Error,
    /// `retry = always`: after a network error and every answer but 204, 3xx and a 200 with
    /// HTML, JSON or JavaScript.
    Always,
    /// `retry = never`.
    Never,
}

/// The meaning of the options of the backend action `action`.
///
/// # Errors
///
/// An unknown or repeated option, a wrong value, two of `signals`, `form` and `payload`, `@get`
/// without one of them, an option that tunes the repeats with `retry = never`, and a name in
/// an object that is repeated or cannot be sent. What is inside a value is not checked here.
pub fn backend_options<'a>(
    action: &Ident,
    options: &'a [JsBackendOption],
) -> Result<BackendOptions<'a>, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut send = None;
    let mut found = BackendOptions {
        send: BackendSend::AllSignals,
        headers: None,
        open_when_hidden: None,
        cancellation: BackendCancellation::Auto,
        retry: BackendRetry::Auto,
        retry_interval: None,
        retry_scaler: None,
        retry_max_wait: None,
        retry_max_count: None,
    };
    let mut tuning = Vec::new();
    let mut tuning_errors = Vec::new();
    for option in options {
        let key = option.key.token.to_string();
        let written = option.value.as_ref().map(|(_, value)| value);
        let value = written.and_then(JsBackendValue::as_data);
        let single = value.and_then(JsData::as_value);
        let wrong = |message: String, help: &str| {
            let start = option.key.token.span();
            let end = written
                .and_then(|value| span_range(&mut value.clone()))
                .map_or(start, |(_, end)| end);
            Diagnostic::spanning(start, end, message).help(help)
        };
        let is_list = matches!(written, Some(JsBackendValue::Signals(_)));
        let list_error = || {
            wrong(
                format!("`{key}` does not take a list of signals"),
                "`signals = [$name]` sends signals, `payload = { name: $name }` an object",
            )
        };
        if seen.contains(&key) {
            diagnostics.push(Diagnostic::new(
                option.key.token.span(),
                format!("`{key}` is given twice"),
            ));
            continue;
        }
        let sends = match key.as_str() {
            "signals" => match (written, single.and_then(word).as_deref()) {
                (Some(JsBackendValue::Signals(list)), _) => Some(if list.signals.is_empty() {
                    BackendSend::NoSignals
                } else {
                    BackendSend::Signals(list)
                }),
                (_, Some("all")) => Some(BackendSend::AllSignals),
                (_, Some("none")) => Some(BackendSend::NoSignals),
                _ => {
                    diagnostics.push(wrong(
                        format!("`@{action}` takes `signals = all`, `none` or a list `[$name]`"),
                        "`all` sends every signal but the local ones, `$_name` (Datastar's \
                         default), `none` sends none, a list `signals = [$name]` sends the signals in it",
                    ));
                    None
                }
            },
            "form" => match written {
                None => Some(BackendSend::Form(None)),
                Some(JsBackendValue::Data(JsData::Value(JsExpr::Id(item)))) => {
                    Some(BackendSend::Form(Some(item)))
                }
                Some(_) => {
                    diagnostics.push(wrong(
                        format!("`@{action}` takes `form` or `form = #id`"),
                        "`form` sends the form around the element, `form = #id` the form with \
                         that id",
                    ));
                    None
                }
            },
            "payload" if is_list => {
                diagnostics.push(list_error());
                None
            }
            "payload" => {
                if let Some(value) = value {
                    if let JsData::Object(object) = value {
                        payload_names(object, &mut diagnostics);
                    }
                    Some(BackendSend::Payload(value))
                } else {
                    diagnostics.push(wrong(
                        "`payload` needs a value".to_owned(),
                        "write `payload = { name: value }`, or `payload = json(&value)` for a \
                         Rust value (`locksley::json`)",
                    ));
                    None
                }
            }
            "headers" => {
                if let Some(JsData::Object(object)) = value {
                    header_names(object, &mut diagnostics);
                    found.headers = Some(object);
                } else {
                    diagnostics.push(wrong(
                        "`headers` takes an object".to_owned(),
                        "write `headers = { \"X-Name\": value }`",
                    ));
                }
                None
            }
            "retry" => {
                match single.and_then(word).as_deref() {
                    Some("auto") => found.retry = BackendRetry::Auto,
                    Some("error") => found.retry = BackendRetry::Error,
                    Some("always") => found.retry = BackendRetry::Always,
                    Some("never") => found.retry = BackendRetry::Never,
                    _ => diagnostics.push(wrong(
                        format!("`@{action}` takes `retry = auto`, `error`, `always` or `never`"),
                        "`auto` (Datastar's default) repeats a request after a network error, \
                         `error` also after a 4xx or 5xx answer, `always` after every answer \
                         but 204, 3xx and a 200 with HTML, JSON or JavaScript (so also after \
                         an empty 200)",
                    )),
                }
                None
            }
            "requestCancellation" => {
                match single.and_then(word).as_deref() {
                    Some("auto") => found.cancellation = BackendCancellation::Auto,
                    Some("cleanup") => found.cancellation = BackendCancellation::Cleanup,
                    Some("disabled") => found.cancellation = BackendCancellation::Disabled,
                    _ => diagnostics.push(wrong(
                        format!(
                            "`@{action}` takes `requestCancellation = auto`, `cleanup` or \
                             `disabled`"
                        ),
                        "`auto` (Datastar's default) aborts a running request with the same \
                         action and URL, `cleanup` also aborts when the element goes away or \
                         its attribute sends another request with the same action, `disabled` \
                         aborts nothing",
                    )),
                }
                None
            }
            "openWhenHidden" | "retryInterval" | "retryScaler" | "retryMaxWait"
            | "retryMaxCount" => {
                let (kind, example, slot) = match key.as_str() {
                    "openWhenHidden" => ("a `Bool`", "true", &mut found.open_when_hidden),
                    "retryInterval" => ("a number", "500", &mut found.retry_interval),
                    "retryScaler" => ("a number", "1.5", &mut found.retry_scaler),
                    "retryMaxWait" => ("a number", "10_000", &mut found.retry_max_wait),
                    _ => ("a number", "100", &mut found.retry_max_count),
                };
                let errors = if key == "openWhenHidden" {
                    &mut diagnostics
                } else {
                    tuning.push(&option.key.token);
                    &mut tuning_errors
                };
                match value {
                    None if is_list => errors.push(list_error()),
                    None => errors.push(wrong(
                        format!("`{key}` needs a value"),
                        &format!("write `{key} = {example}`"),
                    )),
                    Some(JsData::Object(_)) => errors.push(wrong(
                        format!("`{key}` takes {kind}, not an object"),
                        &format!("write `{key} = {example}`"),
                    )),
                    // Only `undefined` gives Datastar's default: `null` counts as 0 or false.
                    Some(JsData::Value(value)) if can_be_null(value) => errors.push(wrong(
                        format!("`{key}` takes {kind}, not `null`"),
                        "leave the option out for Datastar's default",
                    )),
                    Some(JsData::Value(value)) => *slot = Some(value),
                }
                None
            }
            _ => {
                diagnostics.push(
                    Diagnostic::new(
                        option.key.token.span(),
                        format!("`@{action}` has no option `{key}`"),
                    )
                    .help(BACKEND_OPTIONS_HELP),
                );
                None
            }
        };
        if sends.is_some() {
            if send.is_some() {
                diagnostics.push(wrong(
                    format!("`@{action}` sends signals, a form or a payload, only one of them"),
                    "with `form`, Datastar sends the form's fields and no signals; `payload` \
                     takes the place of the signals",
                ));
            }
            send = sends;
        }
        seen.push(key);
    }
    if found.retry == BackendRetry::Never {
        for key in tuning {
            diagnostics.push(
                Diagnostic::new(
                    key.span(),
                    format!("`{key}` does nothing with `retry = never`"),
                )
                .help(format!("leave out `{key}`, or `retry = never`")),
            );
        }
    } else {
        diagnostics.append(&mut tuning_errors);
    }
    if diagnostics.is_empty() && send.is_none() && action == "get" {
        diagnostics.push(
            Diagnostic::new(action.span(), "`@get` states which signals it sends")
                .help("write `@get(Route, signals = none)` or `@get(Route, signals = all)`")
                .help("or send some signals: `@get(Route, signals = [$q])`")
                .help("or send a form's fields and no signals: `@get(Route, form)`")
                .help("or send other values: `@get(Route, payload = { q: $q })`")
                .help(
                    "Datastar puts a GET's signals into the query string, which ends up in \
                     server and proxy access logs",
                ),
        );
    }
    if diagnostics.is_empty() {
        found.send = send.unwrap_or(BackendSend::AllSignals);
        Ok(found)
    } else {
        Err(diagnostics)
    }
}

fn repeated_names(
    object: &JsObject,
    key: impl Fn(String) -> String,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = Vec::new();
    for field in &object.fields {
        let name = field.name.text();
        if name == "__proto__" {
            diagnostics.push(
                Diagnostic::new(
                    field.name.span(),
                    "`__proto__` cannot be a name in an object",
                )
                .help("JavaScript takes its value as the object's prototype and sends no field"),
            );
        }
        let compared = key(name.clone());
        if seen.contains(&compared) {
            diagnostics.push(Diagnostic::new(
                field.name.span(),
                format!("`{name}` is given twice"),
            ));
        }
        seen.push(compared);
    }
}

fn payload_names(object: &JsObject, diagnostics: &mut Vec<Diagnostic>) {
    repeated_names(object, |name| name, diagnostics);
    for field in &object.fields {
        if let JsData::Object(object) = &field.value {
            payload_names(object, diagnostics);
        }
    }
}

fn header_names(object: &JsObject, diagnostics: &mut Vec<Diagnostic>) {
    repeated_names(object, |name| name.to_ascii_lowercase(), diagnostics);
    let is_in = |names: &[&str], name: &str| names.iter().any(|n| n.eq_ignore_ascii_case(name));
    for field in &object.fields {
        let name = field.name.text();
        let lower = name.to_ascii_lowercase();
        // A token: https://www.rfc-editor.org/rfc/rfc9110#section-5.6.2
        let is_token = !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
        let problem = if !is_token {
            Some((
                format!("`{name}` is not a header name"),
                "a header name has ASCII letters, digits and `-`, and no spaces".to_owned(),
            ))
        } else if is_in(DATASTAR_HEADERS, &name) {
            Some((
                format!("the header `{name}` is Datastar's own"),
                format!(
                    "Datastar sets `{}` to what it sends and can read",
                    DATASTAR_HEADERS.join("`, `")
                ),
            ))
        } else if is_in(FORBIDDEN_HEADERS, &name)
            || lower.starts_with("proxy-")
            || lower.starts_with("sec-")
        {
            Some((
                format!("a page cannot set the header `{name}`"),
                "the browser drops it from the request without an error; use a name of your \
                 own, such as `X-Name`"
                    .to_owned(),
            ))
        } else {
            None
        };
        if let Some((message, help)) = problem {
            diagnostics.push(Diagnostic::new(field.name.span(), message).help(help));
            continue;
        }
        let problem = match &field.value {
            JsData::Object(_) => Some(("an object", "send an object with `payload`")),
            JsData::Value(value) if can_be_null(value) => Some((
                "`null`",
                "the browser sends the text `null`; write the text the server expects, such as \
                 `\"\"`",
            )),
            JsData::Value(_) => None,
        };
        if let Some((what, help)) = problem {
            diagnostics.push(
                Diagnostic::new(
                    field.name.span(),
                    format!("the header `{name}` takes one value, not {what}"),
                )
                .help(help),
            );
        }
    }
}

/// Whether a value is the literal `null`, or gives one that is an operand of `? :`, `&&` or `||`.
fn can_be_null(value: &JsExpr) -> bool {
    match value {
        JsExpr::Null(_) => true,
        JsExpr::Ternary(ternary) => can_be_null(&ternary.then) || can_be_null(&ternary.otherwise),
        JsExpr::Binary(binary) => match binary.op {
            JsBinOp::And(_) => can_be_null(&binary.left) || can_be_null(&binary.right),
            JsBinOp::Or(_) => can_be_null(&binary.right),
            _ => false,
        },
        _ => false,
    }
}

/// The single identifier a value is written as: `never`.
fn word(value: &JsExpr) -> Option<String> {
    match value {
        JsExpr::Rust(Rust {
            node: Expr::Path(path),
            ..
        }) if path.qself.is_none() => path.path.get_ident().map(Ident::to_string),
        _ => None,
    }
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
                JsStmt::Filter(filter) => {
                    if statements {
                        self.diagnostics.extend(
                            on(filter, "a filter is not a statement in `js!`")
                                .map(|diagnostic| diagnostic.help(FILTER_PLACE)),
                        );
                    }
                }
                JsStmt::Error(_) => {}
            }
        }
    }

    fn filter(&mut self, filter: &JsFilter) {
        if let Err(diagnostics) = filter_parts(filter) {
            self.diagnostics.extend(diagnostics);
        }
        for part in &filter.parts {
            match &part.value {
                JsFilterValue::Signals(list) => self.signal_list(list),
                JsFilterValue::Pattern(value @ JsExpr::Lit(_)) => self.expr(value),
                JsFilterValue::Pattern(_) => {}
            }
        }
    }

    fn signal_list(&mut self, list: &JsSignalList) {
        for signal in &list.signals {
            self.signal(signal);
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
            JsExpr::Lit(lit) => {
                if let Lit::Str(string) = &lit.token {
                    self.diagnostics
                        .extend(string_suffix(string, SuffixWord::Nothing));
                }
            }
            JsExpr::Null(_) | JsExpr::Splice { .. } | JsExpr::Rust(_) => {}
        }
    }

    fn data(&mut self, data: &JsData) {
        match data {
            JsData::Value(value) => self.expr(value),
            JsData::Object(object) => {
                for field in &object.fields {
                    if let JsFieldName::Str(name) = &field.name {
                        self.diagnostics
                            .extend(string_suffix(&name.token, SuffixWord::Nothing));
                    }
                    self.data(&field.value);
                }
            }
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
                NameKind::Checked(_) => {}
                NameKind::Unlexable(text) => {
                    let diagnostic =
                        on(&plain, names::unlexable_message("id", &text)).map(|diagnostic| {
                            diagnostic
                                .help(format!("write `{}` (unchecked)", names::quoted("#", &text)))
                        });
                    self.diagnostics.extend(diagnostic);
                }
                NameKind::Quoted => self
                    .diagnostics
                    .extend(name_suffix(&plain, SuffixWord::Nothing)),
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
            JsCallArgs::Backend { options, .. } => {
                if let Err(diagnostics) = backend_options(&call.name.token, options) {
                    self.diagnostics.extend(diagnostics);
                }
                // `backend_options` judges the shape of a value, not what is inside it.
                for option in options {
                    match &option.value {
                        Some((_, JsBackendValue::Data(value))) => self.data(value),
                        Some((_, JsBackendValue::Signals(list))) => self.signal_list(list),
                        None => {}
                    }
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
            "@post(X, form)",
            "$menu_from = $open ? #row : #other; @post(X, form = #edit, retry = never)",
            "@get(X, form)",
            "@put(X, retry = never, form = #edit-(id))",
            "@patch(X, form = #(id))",
            "@query(X)",
            "@get(X, signals = [$q])",
            "@post(X, openWhenHidden = null || $a)",
            "@get(X, signals = [])",
            "@get(X, signals = [$q, $_page, $(row.signal()),], retry = never)",
            "@query(X, payload = { q: $q }, retry = never)",
            "@delete(X, signals = none, retry = never)",
            "@post(X, retry = auto)",
            "@post(X, retry = error)",
            "@post(X, retry = always)",
            "@post(X, openWhenHidden = $open, requestCancellation = cleanup)",
            "@post(X, requestCancellation = auto)",
            "@post(X, requestCancellation = disabled, openWhenHidden = false)",
            "@get(X, form, retry = always, retryInterval = 500, retryScaler = 1.5)",
            "@post(X, payload = $title)",
            "@get(X, payload = json(&filter))",
            "@post(X, payload = {})",
            "@post(X, payload = { title: $title, \"a b\": { type: 1, r#fn: #row-(id), }, id: a::B })",
            "@post(X, payload = { a: $open ? #x : #y, A: @f(1) })",
            "@post(X, headers = { \"X-CSRF-Token\": token, Authorization: (bearer) }, form)",
            "@post(X, retryMaxWait = LIMIT, retryMaxCount = (f64::INFINITY))",
            "include = [$q, $_page, $(row.signal()),]",
            "exclude = []",
            "exclude = [$user], include = \"^user\\\\.\"",
            "include = \"/\", exclude = \"src/\"",
            "include = \"/abc\", exclude = \"a/b\"",
            "include = r\"/api/\\d+/v1\", exclude = \"^a/b/i\"",
            "include = (\"/^q$/i\"), exclude = (\"/api/v\")",
            "include = PATTERN, exclude = (format!(\"{a}\"))",
            "include == $q",
            "include != exclude",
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
            (
                "$a == \"x\"y",
                "a string literal takes no suffix: Rust reads `\"x\"y` as one string literal",
            ),
            (
                "@post(X, retry = \"never\"y)",
                "a string literal takes no suffix: Rust reads `\"never\"y` as one string literal",
            ),
            (
                "@post(X, retry = !\"never\"y)",
                "a string literal takes no suffix: Rust reads `\"never\"y` as one string literal",
            ),
            (
                "@post(X, form = # \"x\"y)",
                "a string literal takes no suffix: Rust reads `\"x\"y` as one string literal",
            ),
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
                "`@post` takes `signals = all`, `none` or a list `[$name]`",
            ),
            (
                "@post(X, signals)",
                "`@post` takes `signals = all`, `none` or a list `[$name]`",
            ),
            ("@post(X, form = #a:b)", "id name `a:b` cannot be checked"),
            // The conditional parses, its ids end at the `:`; the option does not take it.
            (
                "@post(X, form = $open ? #a : #b)",
                "`@post` takes `form` or `form = #id`",
            ),
            ("@post(X, headers = h)", "`headers` takes an object"),
            (
                "@post(X, form = \"#edit\")",
                "`@post` takes `form` or `form = #id`",
            ),
            ("@post(X, form = #Edit)", "id name `Edit` cannot be checked"),
            (
                "@post(X, retry = sometimes)",
                "`@post` takes `retry = auto`, `error`, `always` or `never`",
            ),
            (
                "@post(X, retry = \"never\")",
                "`@post` takes `retry = auto`, `error`, `always` or `never`",
            ),
            (
                "@post(X, retry)",
                "`@post` takes `retry = auto`, `error`, `always` or `never`",
            ),
            (
                "@post(X, signals = none, form)",
                "`@post` sends signals, a form or a payload, only one of them",
            ),
            (
                "@post(X, payload = $a, form)",
                "`@post` sends signals, a form or a payload, only one of them",
            ),
            (
                "@post(X, signals = all, payload = {})",
                "`@post` sends signals, a form or a payload, only one of them",
            ),
            ("@post(X, payload)", "`payload` needs a value"),
            ("@post(X, headers)", "`headers` takes an object"),
            (
                "@post(X, retryInterval = {})",
                "`retryInterval` takes a number, not an object",
            ),
            (
                "@post(X, form = {})",
                "`@post` takes `form` or `form = #id`",
            ),
            ("@post(X, headers = { \"\": 1 })", "`` is not a header name"),
            (
                "@post(X, headers = { \"X Name\": 1 })",
                "`X Name` is not a header name",
            ),
            (
                "@post(X, headers = { accept: 1 })",
                "the header `accept` is Datastar's own",
            ),
            (
                "@post(X, headers = { \"sec-x\": 1 })",
                "a page cannot set the header `sec-x`",
            ),
            (
                "@post(X, headers = { \"X-A\": 1, \"x-a\": 2 })",
                "`x-a` is given twice",
            ),
            (
                "@post(X, headers = { \"X-A\": {} })",
                "the header `X-A` takes one value, not an object",
            ),
            (
                "@post(X, headers = { X-A: 1 })",
                "expected `:` after the name `X`",
            ),
            (
                "@post(X, payload = { a: { b: 1, \"b\": 2 } })",
                "`b` is given twice",
            ),
            (
                "@post(X, payload = { r#type: 1, type: 2 })",
                "`type` is given twice",
            ),
            (
                "@post(X, payload = { a: { \"__proto__\": 1 } })",
                "`__proto__` cannot be a name in an object",
            ),
            (
                "@post(X, payload = { a: { b: evt.nope } })",
                "`.nope` is not in `js!`'s table for evt",
            ),
            (
                "@post(X, payload = { a: $a__b })",
                "signal names cannot contain `__`: `a__b`",
            ),
            (
                "@post(X, payload = { \"a\"b: 1 })",
                "a string literal takes no suffix: Rust reads `\"a\"b` as one string literal",
            ),
            (
                "@post(X, payload = { $title })",
                "expected a name in the object",
            ),
            (
                "@post(X, payload = { title })",
                "expected `:` after the name `title`",
            ),
            (
                "@post(X, payload = { a: 1 + 2 })",
                "`+` is not part of `js!`",
            ),
            ("@post(X, payload = { a: 1 b: 2 })", "expected `,` or `}`"),
            (
                "@post(X, payload = { a: #b:c })",
                "id name `b:c` cannot be checked",
            ),
            ("$a = { b: 1 }", "objects are not part of `js!`"),
            ("@f({ include: 1 })", "objects are not part of `js!`"),
            (
                "@post(X, payload = $a ? { b: 1 } : { b: 2 })",
                "objects are not part of `js!`",
            ),
            (
                "@post(X, payload = { a: [1, 2] })",
                "arrays are not part of `js!`",
            ),
            (
                "@post(X, payload: { a: 1 })",
                "unexpected token in `@post(..)`",
            ),
            (
                "@post(X, headers = { \"X-A\": $a ? 1 : null })",
                "the header `X-A` takes one value, not `null`",
            ),
            ("@f({ b: 1 })", "objects are not part of `js!`"),
            ("@post(X, form, form = #a)", "`form` is given twice"),
            (
                "@post(X, requestCancellation = \"cleanup\")",
                "`@post` takes `requestCancellation = auto`, `cleanup` or `disabled`",
            ),
            (
                "@post(X, requestCancellation)",
                "`@post` takes `requestCancellation = auto`, `cleanup` or `disabled`",
            ),
            ("@post(X, openWhenHidden)", "`openWhenHidden` needs a value"),
            (
                "@post(X, openWhenHidden = null)",
                "`openWhenHidden` takes a `Bool`, not `null`",
            ),
            (
                "@post(X, retryMaxCount = null)",
                "`retryMaxCount` takes a number, not `null`",
            ),
            (
                "@post(X, retryInterval = 5, retry = never)",
                "`retryInterval` does nothing with `retry = never`",
            ),
            (
                "@post(X, openWhenHidden = $a ? true : $b ? null : false)",
                "`openWhenHidden` takes a `Bool`, not `null`",
            ),
            (
                "@post(X, retryInterval = 1000 * 2)",
                "`*` is not part of `js!`",
            ),
            (
                "@post(X, retryScaler = evt.nope)",
                "`.nope` is not in `js!`'s table for evt",
            ),
            (
                "@post(X, retry_interval = 5)",
                "`@post` has no option `retry_interval`",
            ),
            ("@post(X,)", "expected an option of `@post` after `,`"),
            ("@query()", "`@query` takes a typed route"),
            ("@post(X, signal = [$q])", "`@post` has no option `signal`"),
            (
                "@post(X, payload = [$q])",
                "`payload` does not take a list of signals",
            ),
            (
                "@post(X, payload = [$q, 1])",
                "arrays are not part of `js!`",
            ),
            ("@post(X, payload = [])", "arrays are not part of `js!`"),
            (
                "@post(X, retryInterval = [$q], retry = never)",
                "`retryInterval` does nothing with `retry = never`",
            ),
            (
                "@post(X, headers = { \"User-Agent\": 1 })",
                "a page cannot set the header `User-Agent`",
            ),
            (
                "@post(X, headers = { A: $a || null })",
                "the header `A` takes one value, not `null`",
            ),
            (
                "@post(X, openWhenHidden = null && $a)",
                "`openWhenHidden` takes a `Bool`, not `null`",
            ),
            (
                "@post(X, headers = { A: $a && null })",
                "the header `A` takes one value, not `null`",
            ),
            (
                "@post(X, form = [$q])",
                "`@post` takes `form` or `form = #id`",
            ),
            ("@post(X, headers = [$q])", "`headers` takes an object"),
            (
                "@post(X, requestCancellation = [$q])",
                "`@post` takes `requestCancellation = auto`, `cleanup` or `disabled`",
            ),
            (
                "@post(X, openWhenHidden = [$q])",
                "`openWhenHidden` does not take a list of signals",
            ),
            (
                "@post(X, retryInterval = [$q])",
                "`retryInterval` does not take a list of signals",
            ),
            (
                "@post(X, retry = [$q])",
                "`@post` takes `retry = auto`, `error`, `always` or `never`",
            ),
            ("@post(X, signals = [q])", "expected a signal in the list"),
            ("@post(X, signals = [$a $b])", "expected `,` or `]`"),
            ("@post(X, signals = [$a.b])", "expected `,` or `]`"),
            (
                "@post(X, signals = [$a__b])",
                "signal names cannot contain `__`: `a__b`",
            ),
            (
                "@post(X, signals = $a)",
                "`@post` takes `signals = all`, `none` or a list `[$name]`",
            ),
            (
                "@post(X, signals = [$a], payload = {})",
                "`@post` sends signals, a form or a payload, only one of them",
            ),
            (
                "@post(X, { retry })",
                "expected an option of `@post` after `,`",
            ),
            (
                "@post(X, form signals = all)",
                "unexpected token in `@post(..)`",
            ),
            (
                "@get(X, retry = never)",
                "`@get` states which signals it sends",
            ),
            ("$a ?? 1", "`??` is not part of `js!`"),
            ("x = 1", "only signals can be assigned in `js!`"),
            ("includes = [$q]", "only signals can be assigned in `js!`"),
            ("include = [$q], include = [$r]", "`include` is given twice"),
            (
                "include = $q",
                "`include` takes a list of signals or a regular expression",
            ),
            (
                "exclude = 1",
                "`exclude` takes a list of signals or a regular expression",
            ),
            (
                "include = \"/^q$/i\"",
                "a regular expression in a filter is written without slashes and flags",
            ),
            (
                "include = \"/q/i\"",
                "a regular expression in a filter is written without slashes and flags",
            ),
            (
                "include = \"/api/v\"",
                "a regular expression in a filter is written without slashes and flags",
            ),
            (
                "include = \"/^q$/\"",
                "a regular expression in a filter is written without slashes and flags",
            ),
            ("{ include: /^q$/ }", "a filter in `js!` is not an object"),
            (
                "include = /^q$/",
                "a regular expression in a filter is a string",
            ),
            ("include = [$q.a]", "expected `,` or `]`"),
            ("include = [\"q\"]", "expected a signal in the list"),
            (
                "include = [$a__b]",
                "signal names cannot contain `__`: `a__b`",
            ),
            (
                "include = \"q\"x",
                "a string literal takes no suffix: Rust reads `\"q\"x` as one string literal",
            ),
            (
                "include = [$q], $a",
                "expected `include = ..` or `exclude = ..` after `,`",
            ),
            (
                "include = [$q] exclude = [$r]",
                "expected `,` or the end of the filter",
            ),
            ("include = \"a\" + b", "`+` is not part of `js!`"),
            ("include = #a:b", "id name `a:b` cannot be checked"),
            (
                "include = [$q]; $a = 1",
                "a filter is not a statement in `js!`",
            ),
            (
                "if $a { include = [$q] }",
                "a filter is not a statement in `js!`",
            ),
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
    fn a_useless_option_has_one_error() {
        for source in [
            "@post(X, retryInterval, retry = never)",
            "@post(X, retry = never, retryInterval = null)",
        ] {
            assert_eq!(
                messages(source),
                ["`retryInterval` does nothing with `retry = never`"],
                "{source}"
            );
        }
    }

    #[test]
    fn a_filter_belongs_to_its_attributes() {
        for (mode, source, expected) in [
            (JsMode::Filter, "include = [$q]", None),
            (JsMode::Filter, "filter", None),
            (JsMode::Filter, "(filter);", None),
            (JsMode::Filter, "include = [$q],", None),
            (JsMode::Filter, "include = [$q];", None),
            (
                JsMode::Filter,
                "include = [$q]; $a = 1",
                Some("`x` takes one filter"),
            ),
            (JsMode::Filter, "$q", Some("`x` takes one filter")),
            (
                JsMode::Filter,
                "$q == evt.nope; $a = 1",
                Some("`x` takes one filter"),
            ),
            (
                JsMode::Filter,
                "include = 1",
                Some("`include` takes a list of signals or a regular expression"),
            ),
            (
                JsMode::Value,
                "include = 1",
                Some("`x` takes a value, not a filter"),
            ),
            (
                JsMode::Value,
                "include = [$q]; $a = 1",
                Some("`x` takes one value, not statements"),
            ),
            (
                JsMode::Statements,
                "include = [$q]",
                Some("a filter is not a statement in `js!`"),
            ),
        ] {
            let found: Vec<String> = check(&parse(source).block, mode, "x")
                .into_iter()
                .map(|diagnostic| diagnostic.message)
                .collect();
            assert_eq!(found, Vec::from_iter(expected), "{source}");
        }
    }

    /// The formatter refuses a file with parse errors.
    #[test]
    fn a_string_suffix_is_not_a_parse_error() {
        for source in [
            "\"a\"b",
            "@post(X, form = # \"x\"y)",
            "if $a == \"x\"y { @f() }",
        ] {
            assert!(parse(source).diagnostics.is_empty(), "{source}");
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
    fn headers_that_would_be_lost_are_errors() {
        let forbidden = FORBIDDEN_HEADERS.iter().chain(&["Proxy-X", "Sec-X"]);
        for (names, problem) in [
            (forbidden.copied().collect::<Vec<_>>(), "a page cannot set"),
            (DATASTAR_HEADERS.to_vec(), "is Datastar's own"),
        ] {
            for name in names {
                for name in [name.to_owned(), name.to_ascii_lowercase()] {
                    let body = format!("@post(X, headers = {{ \"{name}\": 1 }})");
                    let messages = messages(&body);
                    assert!(
                        matches!(messages.as_slice(), [message] if message.contains(problem)),
                        "{name}: {messages:?}"
                    );
                }
            }
        }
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
