// Derived from maud_macros-0.28.0/src/ast.rs (the `DiagnosticParse` impls).

//! The parser: Maud's grammar on `syn`'s `ParseStream`, with Maud's soft diagnostics and
//! error recovery.
//!
//! Recovery: [`Markups`] parses each markup on a fork. On success the stream advances to
//! the fork. On a hard error the error becomes a diagnostic and the parser skips the
//! failed markup (see [`skip_failed_markup`]): at least up to where the failed parse
//! stopped, then on to the `;` or brace group that ends the markup. The skipped trees
//! become an [`ErrorNode`]. Because blocks are delimited groups, an error inside a block
//! stays inside that block. A match arm recovers only from a string suffix that stops the
//! parse ([`arm_body`]). Other hard errors fall back to the enclosing `Markups`.

use std::cell::Cell;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use syn::{
    Error, Expr, Ident, Lit, LitBool, LitFloat, LitInt, LitStr, Local, Pat, Stmt, braced,
    bracketed,
    buffer::Cursor,
    ext::IdentExt,
    parenthesized,
    parse::{Lookahead1, Parse, ParseStream, Parser, discouraged::Speculative},
    punctuated::Punctuated,
    token::{Brace, Bracket, Comma, Let, Or, Paren},
};

use crate::{
    ast::{
        At, Attribute, AttributeType, Block, Colon, ControlFlow, ControlFlowKind, Delim, Dollar,
        Dot, Element, ElementBody, ElementId, Else, Eq, ErrorNode, For, ForExpr, HtmlLit, HtmlName,
        HtmlNameFragment, HtmlNameOrMarkup, HtmlNamePunct, IdFragment, IdHole, IdName, IdRefItem,
        IdRefValue, If, IfExpr, IfOrBlock, In, JsMacro, Markup, Markups, Match, MatchArm,
        MatchExpr, Minus, NoElement, Pound, Question, Rust, Semi, Slash, Toggler, Tok, While,
        WhileExpr,
    },
    check::{SuffixWord, string_suffix},
    diagnostic::Diagnostic,
    walk::{Walk, span_range},
};

/// Parsing with a list of soft diagnostics on the side, as in Maud.
pub(crate) trait DiagnosticParse: Sized {
    fn diagnostic_parse(input: ParseStream, diagnostics: &mut Vec<Diagnostic>)
    -> syn::Result<Self>;
}

/// An implementation of `DiagnosticParse::diagnostic_parse`.
type DiagnosticParseFn<T> = fn(ParseStream, &mut Vec<Diagnostic>) -> syn::Result<T>;

/// A context that may or may not allow elements.
///
/// An attribute accepts almost the same syntax as an element body, except that child
/// elements are not allowed. The trait abstracts over whether an element is allowed.
pub(crate) trait MaybeElement: Sized + Walk {
    /// If an element can be parsed here, returns a parser for the rest of the element.
    fn should_parse(lookahead: &Lookahead1<'_>) -> Option<DiagnosticParseFn<Self>>;
}

impl MaybeElement for NoElement {
    fn should_parse(_lookahead: &Lookahead1<'_>) -> Option<DiagnosticParseFn<Self>> {
        None
    }
}

impl MaybeElement for Element {
    fn should_parse(lookahead: &Lookahead1<'_>) -> Option<DiagnosticParseFn<Self>> {
        if lookahead.peek(Ident::peek_any) || lookahead.peek(Dot) || lookahead.peek(Pound) {
            Some(Element::diagnostic_parse)
        } else {
            None
        }
    }
}

trait DiagnosticParseExt {
    fn diagnostic_parse<T: DiagnosticParse>(
        self,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<T>;
}

impl DiagnosticParseExt for ParseStream<'_> {
    fn diagnostic_parse<T: DiagnosticParse>(
        self,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<T> {
        T::diagnostic_parse(self, diagnostics)
    }
}

impl<T: DiagnosticParse> DiagnosticParse for Box<T> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        Ok(Box::new(input.diagnostic_parse(diagnostics)?))
    }
}

/// A diagnostic covering all tokens of `node`.
fn diagnostic_on(node: &mut impl Walk, message: impl Into<String>) -> Option<Diagnostic> {
    span_range(node).map(|(start, end)| Diagnostic::spanning(start, end, message))
}

fn tok<T: syn::parse::Parse>(input: ParseStream) -> syn::Result<Tok<T>> {
    input.parse().map(Tok::new)
}

fn rust<T>(node: T) -> Rust<T> {
    Rust::new(node)
}

thread_local! {
    /// Whether [`rust_code`] looks for leftover tokens: only in the second parse of
    /// [`parse_recovering`].
    static FIND_LEFTOVERS: Cell<bool> = const { Cell::new(false) };
    /// Whether [`as_maud`] is running.
    static AS_MAUD: Cell<bool> = const { Cell::new(false) };
}

/// Parses all of `tokens` as a `T` that recovers from errors.
///
/// `syn` reports tokens left in a group inside Rust code (`a[b c]`) only at the end of the
/// whole input, which bypasses recovery. The input is then parsed once more, with
/// [`rust_code`] reporting them where they are. Input without that error is parsed once:
/// the macros' speed depends on it.
pub(crate) fn parse_recovering<T: DiagnosticParse>(
    tokens: TokenStream,
) -> (syn::Result<T>, Vec<Diagnostic>) {
    fn parse<T: DiagnosticParse>(tokens: TokenStream) -> (syn::Result<T>, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let result = Parser::parse2(
            |input: ParseStream| T::diagnostic_parse(input, &mut diagnostics),
            tokens,
        );
        (result, diagnostics)
    }

    /// Clears the flag also when the parse panics.
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            FIND_LEFTOVERS.set(false);
        }
    }

    let first = parse(tokens.clone());
    if first.0.is_ok() {
        return first;
    }
    FIND_LEFTOVERS.set(true);
    let _reset = Reset;
    parse(tokens)
}

/// Runs `parse` with names read as Maud does: a `.` never continues a `data-` name.
pub(crate) fn as_maud<T>(parse: impl FnOnce() -> T) -> T {
    /// Clears the flag also when the parse panics.
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            AS_MAUD.set(false);
        }
    }
    AS_MAUD.set(true);
    let _reset = Reset;
    parse()
}

/// Parses Rust code with a parser of `syn`. In the second parse of [`parse_recovering`],
/// tokens left in a group inside the code are an error here: the code is parsed again on
/// its own, where `syn` reports them at the end of the code.
pub(crate) fn rust_code<T>(
    input: ParseStream,
    parse: fn(ParseStream) -> syn::Result<T>,
) -> syn::Result<Rust<T>> {
    let start = input.cursor();
    let node = parse(input)?;
    if FIND_LEFTOVERS.get() {
        // Only an error after a complete parse is about leftover tokens.
        let mut complete = false;
        let again = Parser::parse2(
            |code: ParseStream| {
                parse(code)?;
                complete = code.is_empty();
                Ok(())
            },
            tokens_between(start, input.cursor()),
        );
        if complete {
            again?;
        }
    }
    Ok(rust(node))
}

/// The token trees from `start` up to `end`, two positions in the same group.
pub(crate) fn tokens_between(start: Cursor, end: Cursor) -> TokenStream {
    let mut tokens = TokenStream::new();
    let mut cursor = start;
    while cursor < end {
        let Some((tree, next)) = cursor.token_tree() else {
            break;
        };
        tokens.extend([tree]);
        cursor = next;
    }
    tokens
}

/// Errors if a delimited group has tokens left after its contents were parsed. This is
/// the error `syn` would otherwise report only at the end of the whole input, which would
/// bypass recovery.
fn expect_empty(content: ParseStream, close: &str) -> syn::Result<()> {
    if content.is_empty() {
        Ok(())
    } else {
        Err(content.error(format!("unexpected token, expected `{close}`")))
    }
}

/// Skips the token trees of a markup that failed to parse and returns them as an error
/// node. `reached` is where the failed parse stopped (the token it failed on, or the end of
/// the group it failed in).
///
/// The skip goes at least up to `reached`, so no token the failed parse looked at is parsed
/// again (its diagnostics are never reported twice). From there it continues until it has
/// consumed a stop: a `;` or a brace group that ends the markup. A brace group or `;`
/// directly after `.`, `#`, `=` or `!` is a class, id, attribute or `js!` value, not an
/// end. In a match arm (`arm`) the skip also ends before the arm's `,`. For a
/// control flow construct (starting with `@`), a brace group followed by `=`, `in` or `|`
/// belongs to a pattern in the head, and an `@else` after the body is skipped with it.
/// This is a heuristic: a head brace followed by anything else (`@for Foo { a } y in xs`)
/// still ends the skip, and the rest may then report a follow-up error.
/// Consumes at least one token tree unless the stream is empty.
fn skip_failed_markup(input: ParseStream, reached: Cursor, arm: bool) -> syn::Result<ErrorNode> {
    let construct = input.peek(At);
    let mut tokens: Vec<TokenTree> = Vec::new();
    while !input.is_empty() {
        if arm && input.peek(Comma) && input.cursor() >= reached {
            break;
        }
        let after_attr_punct = matches!(
            tokens.last(),
            Some(TokenTree::Punct(punct)) if matches!(punct.as_char(), '.' | '#' | '=' | '!')
        );
        let tree: TokenTree = input.parse()?;
        let stop = !after_attr_punct
            && match &tree {
                TokenTree::Punct(punct) => punct.as_char() == ';',
                TokenTree::Group(group) => {
                    group.delimiter() == Delimiter::Brace
                        && !(construct && (input.peek(Eq) || input.peek(In) || input.peek(Or)))
                }
                TokenTree::Ident(_) | TokenTree::Literal(_) => false,
            };
        let is_brace = matches!(&tree, TokenTree::Group(_));
        tokens.push(tree);
        if stop && input.cursor() >= reached {
            if construct && is_brace && input.peek(At) && input.peek2(Else) {
                tokens.push(input.parse()?);
                tokens.push(input.parse()?);
                continue;
            }
            break;
        }
    }
    Ok(ErrorNode {
        tokens,
        trivia: String::new(),
        text: None,
    })
}

impl<E: MaybeElement> DiagnosticParse for Markups<E> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let mut markups = Vec::new();
        while !input.is_empty() {
            let fork = input.fork();
            match markup_in_block(&fork, diagnostics) {
                Ok(markup) => {
                    input.advance_to(&fork);
                    markups.push(markup);
                }
                Err(error) => {
                    match glued_suffix(input, fork.cursor()) {
                        Some(diagnostic) => diagnostics.push(diagnostic),
                        None => diagnostics.extend(Diagnostic::from_syn(error)),
                    }
                    markups.push(Markup::Error(skip_failed_markup(
                        input,
                        fork.cursor(),
                        false,
                    )?));
                }
            }
        }
        Ok(Self { markups })
    }
}

/// The error to report for an element that fails to parse directly after a string literal
/// with a suffix. In `title="x"class=(y)` Rust lexes `"x"class` as one literal, so the parse
/// stops at the `=`, and the [`check`](crate::check) pass never sees the literal. Only a
/// token that continues an attribute counts: before anything else, the error of the parse
/// stands.
///
/// `input` is at the failed markup, `reached` where its parse stopped.
fn glued_suffix(input: ParseStream, reached: Cursor) -> Option<Diagnostic> {
    // In control flow, a literal before the failure is Rust code.
    if input.peek(At) {
        return None;
    }
    let TokenTree::Literal(literal) = tokens_between(input.cursor(), reached).into_iter().last()?
    else {
        return None;
    };
    let Lit::Str(string) = Lit::new(literal) else {
        return None;
    };
    let continues = reached
        .punct()
        .is_some_and(|(next, _)| matches!(next.as_char(), '=' | '-' | ':' | '?'))
        || reached.group(Delimiter::Bracket).is_some();
    if !continues {
        return None;
    }
    string_suffix(&string, SuffixWord::AttributeStart)
}

/// Parses a markup in a context where `@let` is allowed.
fn markup_in_block<E: MaybeElement>(
    input: ParseStream,
    diagnostics: &mut Vec<Diagnostic>,
) -> syn::Result<Markup<E>> {
    if input.peek(Let)
        || input.peek(If)
        || input.peek(Else)
        || input.peek(For)
        || input.peek(While)
        || input.peek(Match)
    {
        let keyword = input.call(Ident::parse_any)?;
        diagnostics.push(
            Diagnostic::new(keyword.span(), format!("found keyword `{keyword}`"))
                .help(format!("should this be `@{keyword}`?")),
        );
        let markup = markup_after_keyword(input, diagnostics)?;
        return Ok(Markup::StrayKeyword {
            keyword: Tok::new(keyword),
            markup: Box::new(markup),
        });
    }

    markup_after_keyword(input, diagnostics)
}

fn markup_after_keyword<E: MaybeElement>(
    input: ParseStream,
    diagnostics: &mut Vec<Diagnostic>,
) -> syn::Result<Markup<E>> {
    let lookahead = input.lookahead1();

    if lookahead.peek(Brace) {
        input.diagnostic_parse(diagnostics).map(Markup::Block)
    } else if lookahead.peek(Lit) {
        input.diagnostic_parse(diagnostics).map(Markup::Lit)
    } else if lookahead.peek(Paren) {
        let content;
        let paren = parenthesized!(content in input);
        let expr = rust_code(&content, Expr::parse)?;
        expect_empty(&content, ")")?;
        Ok(Markup::Splice {
            paren: Delim::new(paren),
            expr,
        })
    } else if let Some(parse_element) = E::should_parse(&lookahead) {
        parse_element(input, diagnostics).map(Markup::Element)
    } else if lookahead.peek(At) {
        input.diagnostic_parse(diagnostics).map(Markup::ControlFlow)
    } else if lookahead.peek(Semi) {
        tok(input).map(Markup::Semi)
    } else {
        Err(lookahead.error())
    }
}

impl<E: MaybeElement> DiagnosticParse for Markup<E> {
    /// Parses a markup outside a block, where `@let` is reported.
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let mut markup = markup_in_block(input, diagnostics)?;

        if let Self::ControlFlow(ControlFlow {
            kind: ControlFlowKind::Let(_),
            ..
        }) = &markup
        {
            diagnostics.extend(diagnostic_on(
                &mut markup,
                "`@let` bindings are only allowed inside blocks",
            ));
        }

        Ok(markup)
    }
}

impl DiagnosticParse for Element {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let name = if input.peek(Ident::peek_any) {
            Some(input.diagnostic_parse(diagnostics)?)
        } else {
            None
        };

        let mut id_pushed = false;
        let mut attrs = Vec::new();

        while input.peek(Ident::peek_any) || input.peek(Lit) || input.peek(Dot) || input.peek(Pound)
        {
            let mut attr = input.diagnostic_parse(diagnostics)?;

            if let Attribute::Id { .. } = attr {
                if id_pushed {
                    // A hard error in Maud; soft here, so the element is still generated.
                    diagnostics.extend(diagnostic_on(
                        &mut attr,
                        "duplicate id (`#`) attribute specified",
                    ));
                }
                id_pushed = true;
            }

            attrs.push(attr);
        }

        if !(input.peek(Brace) || input.peek(Semi) || input.peek(Slash)) {
            let lookahead = input.lookahead1();

            lookahead.peek(Ident::peek_any);
            lookahead.peek(Lit);
            lookahead.peek(Dot);
            lookahead.peek(Pound);

            lookahead.peek(Brace);
            lookahead.peek(Semi);

            return Err(lookahead.error());
        }

        Ok(Self {
            name,
            attrs,
            body: input.diagnostic_parse(diagnostics)?,
        })
    }
}

impl DiagnosticParse for ElementBody {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if lookahead.peek(Semi) {
            tok(input).map(Self::Void)
        } else if lookahead.peek(Brace) {
            input.diagnostic_parse(diagnostics).map(Self::Block)
        } else if lookahead.peek(Slash) {
            let slash: Tok<Slash> = tok(input)?;
            diagnostics.push(
                Diagnostic::new(slash.token.span, "void elements must use `;`, not `/`")
                    .help("change this to `;`")
                    .help("see https://github.com/lambda-fairy/maud/pull/315 for details"),
            );
            Ok(Self::VoidSlash(slash))
        } else {
            Err(lookahead.error())
        }
    }
}

impl<E: MaybeElement> DiagnosticParse for Block<E> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let content;
        let brace = braced!(content in input);
        Ok(Self {
            brace: Delim::new(brace),
            markups: content.diagnostic_parse(diagnostics)?,
        })
    }
}

impl DiagnosticParse for Attribute {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if lookahead.peek(Dot) {
            Ok(Self::Class {
                dot: tok(input)?,
                name: input.diagnostic_parse(diagnostics)?,
                toggler: {
                    let lookahead = input.lookahead1();

                    if lookahead.peek(Bracket) {
                        Some(input.diagnostic_parse(diagnostics)?)
                    } else {
                        None
                    }
                },
            })
        } else if lookahead.peek(Pound) {
            Ok(Self::Id {
                pound: tok(input)?,
                id: input.diagnostic_parse(diagnostics)?,
            })
        } else {
            let name = html_name(input, diagnostics, true)?;

            let question = if input.peek(Question) {
                Some(tok(input)?)
            } else {
                None
            };

            // `attr=true` and `attr=false`: the name is kept for the help text.
            let bool_value_name =
                (input.peek(Eq) && input.peek2(LitBool)).then(|| name.to_string());

            let mut attr = Self::Named {
                name,
                question,
                attr_type: input.diagnostic_parse(diagnostics)?,
            };

            if let Some(name) = bool_value_name
                && let Some(diagnostic) =
                    diagnostic_on(&mut attr, "attribute value must be a string")
            {
                diagnostics.push(
                    diagnostic
                        .help(format!(
                            "to declare an empty attribute, omit the equals sign: `{name}`"
                        ))
                        .help(format!(
                            "to toggle the attribute, use square brackets: \
                             `{name}[some_boolean_flag]`"
                        )),
                );
            }

            Ok(attr)
        }
    }
}

impl DiagnosticParse for HtmlNameOrMarkup {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        if input.peek(Ident::peek_any) || input.peek(Lit) {
            input.diagnostic_parse(diagnostics).map(Self::HtmlName)
        } else {
            input.diagnostic_parse(diagnostics).map(Self::Markup)
        }
    }
}

impl DiagnosticParse for ElementId {
    /// After `#`: a name (also a family), a splice, or any other markup (the block form).
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        if input.peek(Ident::peek_any) || input.peek(Lit) || input.peek(Paren) {
            input.diagnostic_parse(diagnostics).map(Self::Value)
        } else {
            input.diagnostic_parse(diagnostics).map(Self::Markup)
        }
    }
}

impl DiagnosticParse for IdRefValue {
    /// After `#`: `(expr)` is a splice, anything else a name.
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        if input.peek(Paren) {
            let content;
            let paren = parenthesized!(content in input);
            let expr = rust_code(&content, Expr::parse)?;
            expect_empty(&content, ")")?;
            Ok(Self::Splice {
                paren: Delim::new(paren),
                expr,
            })
        } else {
            input.diagnostic_parse(diagnostics).map(Self::Name)
        }
    }
}

impl DiagnosticParse for AttributeType {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if lookahead.peek(Eq) {
            let eq = tok(input)?;

            if let Some(js) = js_macro(input, diagnostics)? {
                Ok(Self::Js { eq, js })
            } else if input.peek(Dollar) && input.peek2(Ident::peek_any) {
                Ok(Self::Signal {
                    eq,
                    dollar: tok(input)?,
                    name: Tok::new(input.call(Ident::parse_any)?),
                })
            } else if input.peek(Pound) {
                // Exactly one item; a `#` after it parses as the element's id (which the
                // check reports as misplaced).
                Ok(Self::IdRef {
                    eq,
                    item: input.diagnostic_parse(diagnostics)?,
                })
            } else if starts_id_ref_list(input) {
                let content;
                let paren = parenthesized!(content in input);
                let mut items = Vec::new();
                while !content.is_empty() {
                    items.push(id_ref_list_item(&content, diagnostics)?);
                }
                Ok(Self::IdRefList {
                    eq,
                    paren: Delim::new(paren),
                    items,
                })
            } else if input.peek(Bracket) {
                Ok(Self::Optional {
                    eq,
                    toggler: input.diagnostic_parse(diagnostics)?,
                })
            } else {
                Ok(Self::Normal {
                    eq,
                    value: input.diagnostic_parse(diagnostics)?,
                })
            }
        } else if lookahead.peek(Bracket) {
            Ok(Self::Empty(Some(input.diagnostic_parse(diagnostics)?)))
        } else {
            Ok(Self::Empty(None))
        }
    }
}

/// `js!{ .. }` as an attribute value, if the input starts with `js!`. Diagnostics of the
/// body are recovered inside it and pushed to `diagnostics`; `js!(..)` and `js![..]` are
/// errors.
fn js_macro(input: ParseStream, diagnostics: &mut Vec<Diagnostic>) -> syn::Result<Option<JsMacro>> {
    let is_js = input.cursor().ident().is_some_and(|(ident, rest)| {
        ident == "js" && rest.punct().is_some_and(|(p, _)| p.as_char() == '!')
    });
    if !is_js {
        return Ok(None);
    }
    let name = Tok::new(input.call(Ident::parse_any)?);
    let bang = tok(input)?;
    if !input.peek(Brace) {
        return Err(input.error("write `js!{ .. }` with braces"));
    }
    let content;
    let brace = braced!(content in input);
    let block = content.diagnostic_parse(diagnostics)?;
    Ok(Some(JsMacro {
        name,
        bang,
        brace: Delim::new(brace),
        block,
    }))
}

/// Whether the input starts with a parenthesised group whose first token is `#`: a list
/// of ids (`attr=(#a #b)`). Any other `(..)` is a Rust splice: a Rust expression does not
/// start with `#` on stable Rust.
fn starts_id_ref_list(input: ParseStream) -> bool {
    input
        .cursor()
        .group(Delimiter::Parenthesis)
        .and_then(|(inside, _, _)| inside.punct())
        .is_some_and(|(punct, _)| punct.as_char() == '#')
}

/// Parses one item inside the parentheses of a list of ids. Every token tree there belongs
/// to an item, and each item is `#` followed by a name, a literal or a splice; anything
/// else is an error at the offending token (the one after a `#`, or the token itself).
fn id_ref_list_item(
    input: ParseStream,
    diagnostics: &mut Vec<Diagnostic>,
) -> syn::Result<IdRefItem> {
    if input.peek(Pound) && (input.peek2(Ident::peek_any) || input.peek2(Lit) || input.peek2(Paren))
    {
        return input.diagnostic_parse(diagnostics);
    }
    let span = if input.peek(Pound) {
        let fork = input.fork();
        fork.parse::<Pound>()?;
        if fork.is_empty() {
            fork.span()
        } else {
            fork.parse::<TokenTree>()?.span()
        }
    } else {
        input.fork().parse::<TokenTree>()?.span()
    };
    Err(Error::new(
        span,
        "expected an id in a list of ids: `#name`, `# \"name\"` or `#(expr)`",
    ))
}

impl DiagnosticParse for IdRefItem {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        Ok(Self {
            pound: tok(input)?,
            value: input.diagnostic_parse(diagnostics)?,
        })
    }
}

impl DiagnosticParse for HtmlName {
    /// An element, class or id name: fragments separated by `-` or `:`.
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        html_name(input, diagnostics, false)
    }
}

impl DiagnosticParse for IdName {
    /// An id name in a template or in `id!`: a `:` continues the name, and the check
    /// reports it.
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        id_name(input, diagnostics, true)
    }
}

/// Parses an id name: fragments separated by `-` (or `:`, with `colons`), where a `-` may
/// be followed by a hole in parentheses (an id family, `task-(id)`).
///
/// No unquoted id with a `:` passes the check, so `colons` only decides which error such a
/// name gets, and whether a `:` after an id is left for the caller.
fn id_name(
    input: ParseStream,
    diagnostics: &mut Vec<Diagnostic>,
    colons: bool,
) -> syn::Result<IdName> {
    let mut name = Punctuated::new();
    loop {
        // A hole only follows a `-`, never starts a name (`#(expr)` is a splice).
        let fragment = if !name.is_empty() && input.peek(Paren) {
            IdFragment::Hole(id_hole(input)?)
        } else if !colons && !name.is_empty() && (input.is_empty() || input.peek(Colon)) {
            // An `HtmlNameFragment` may be empty before a `:`, but here the `:` is not part
            // of the name.
            return Err(input.error("expected a name or a hole `(expr)` after the `-` of an id"));
        } else {
            IdFragment::Name(input.diagnostic_parse(diagnostics)?)
        };
        let hole = matches!(fragment, IdFragment::Hole(_));
        name.push_value(fragment);
        if hole && input.peek(Paren) {
            // Two holes side by side would render ambiguously (`1` `23` and `12` `3`).
            // `id!` rewrites the form in the example (`parse_id_name`).
            let so_far = IdName { name: name.clone() };
            return Err(input.error(format!(
                "holes of an id family are separated by `-`: write `#{so_far}-(..)`"
            )));
        }
        if input.peek(Minus) || (colons && input.peek(Colon)) {
            name.push_punct(input.diagnostic_parse(diagnostics)?);
        } else {
            break;
        }
    }
    Ok(IdName { name })
}

/// Parses an id in `js!`: `#name`, `# "name"` or `#(expr)`. A `:` ends the name, because it
/// separates the branches of a conditional (`$open ? #row : #other`).
pub(crate) fn js_id(
    input: ParseStream,
    diagnostics: &mut Vec<Diagnostic>,
) -> syn::Result<IdRefItem> {
    Ok(IdRefItem {
        pound: tok(input)?,
        value: if input.peek(Paren) {
            input.diagnostic_parse(diagnostics)?
        } else {
            IdRefValue::Name(id_name(input, diagnostics, false)?)
        },
    })
}

/// A hole of an id family: `(expr)`, or an empty `()` that the check reports.
fn id_hole(input: ParseStream) -> syn::Result<IdHole> {
    let content;
    let paren = parenthesized!(content in input);
    let expr = if content.is_empty() {
        None
    } else {
        let expr = rust_code(&content, Expr::parse)?;
        expect_empty(&content, ")")?;
        Some(expr)
    };
    Ok(IdHole {
        paren: Delim::new(paren),
        expr,
    })
}

/// Parses an HTML name.
///
/// In a named attribute's name (`attribute`) that starts with a bare
/// `data` and `-` (any case), once a `:` or a bare fragment containing `__` has appeared,
/// a `.` followed by an identifier or an integer literal continues the name: modifier
/// tags, `data-on:input__debounce.300ms.leading`, and signal paths in keys,
/// `data-bind:form.title`. This is unambiguous because an element's classes come before
/// its named attributes (checked in [`check`](crate::check)). Elsewhere a
/// `.` ends the name, so `.block__elem.x` stays two classes, and `xml:lang .x` and
/// `foo__bar .x` are an attribute and a (misplaced) class.
///
/// A `.` followed by a string literal continues such a name only directly after the fragment
/// containing `__`: a modifier's first tag, `data-bind:tags__prop."selected-tags"`. Later it is
/// a (misplaced) quoted class; glued to an integer tag, `25."x"` would lex as a float. The
/// fragment may be an integer with a suffix: the `2__prop` of `data-bind:item-2__prop."x"`.
///
/// Maud has no such rule: under [`as_maud`] a `.` always ends the name.
fn html_name(
    input: ParseStream,
    diagnostics: &mut Vec<Diagnostic>,
    attribute: bool,
) -> syn::Result<HtmlName> {
    let mut name = Punctuated::new();
    // Whether a `.` continues the name (a `data-` name after a `:` or a `__`).
    let mut modifiers = false;
    let attribute = attribute && !AS_MAUD.get();

    loop {
        let fragment: HtmlNameFragment = input.diagnostic_parse(diagnostics)?;
        let dunder = matches!(&fragment, HtmlNameFragment::Ident(ident)
            if ident.token.to_string().contains("__"));
        let takes_quoted_tag = dunder
            || matches!(&fragment, HtmlNameFragment::LitInt(lit)
                if !lit.token.suffix().is_empty() && lit.token.to_string().contains("__"));
        name.push_value(fragment);
        modifiers |= attribute && dunder && starts_with_data(&name);

        if input.peek(Minus) || input.peek(Colon) {
            let punct: HtmlNamePunct = input.diagnostic_parse(diagnostics)?;
            modifiers |=
                attribute && matches!(punct, HtmlNamePunct::Colon(_)) && starts_with_data(&name);
            name.push_punct(punct);
        } else if modifiers
            && input.peek(Dot)
            && (input.peek2(Ident::peek_any)
                || input.peek2(LitInt)
                || takes_quoted_tag && input.peek2(LitStr))
        {
            name.push_punct(HtmlNamePunct::Dot(tok(input)?));
        } else if modifiers && input.peek(Dot) && input.peek2(LitFloat) {
            return Err(float_tag_error(input));
        } else {
            break;
        }
    }

    Ok(HtmlName { name })
}

/// Whether a name so far starts with a bare `data` (any case) followed by `-`: the
/// syntactic test for the dot rule above (`data-bind:form.title`,
/// `data-on:input__debounce.300ms`).
fn starts_with_data(name: &Punctuated<HtmlNameFragment, HtmlNamePunct>) -> bool {
    let mut pairs = name.pairs();
    let Some(first) = pairs.next() else {
        return false;
    };
    matches!(first.value(), HtmlNameFragment::Ident(ident) if ident.token.to_string().eq_ignore_ascii_case("data"))
        && matches!(first.punct(), Some(HtmlNamePunct::Hyphen(_)))
}

/// `__throttle.1.5s`: Rust lexes `1.5s` as one float literal, which cannot be a tag. A
/// hard error with the fix, instead of the class parse error that would follow.
fn float_tag_error(input: ParseStream) -> Error {
    let fork = input.fork();
    let float = fork.parse::<Dot>().and_then(|_| fork.parse::<LitFloat>());
    let Ok(float) = float else {
        return input.error("unexpected `.`");
    };
    let text = float.to_string();
    let millis = match float.suffix() {
        "ms" => float.base10_parse::<f64>().ok(),
        "s" => float
            .base10_parse::<f64>()
            .ok()
            .map(|seconds| seconds * 1000.0),
        _ => None,
    };
    let message = match (float.suffix(), millis) {
        ("ms" | "s", Some(millis)) if millis.fract() == 0.0 && millis >= 0.0 => format!(
            "`{text}` cannot be a modifier tag: times are whole numbers with an optional \
             `ms` or `s` suffix\nhelp: write `{millis}ms`"
        ),
        ("ms", _) => format!(
            "`{text}` cannot be a modifier tag: milliseconds are whole numbers\nhelp: write a \
             whole number of milliseconds"
        ),
        ("s", _) => format!(
            "`{text}` cannot be a modifier tag: times are whole numbers with an optional \
             `ms` or `s` suffix\nhelp: write the time in milliseconds, such as `1500ms`"
        ),
        _ => format!(
            "`{text}` cannot be a modifier tag: modifier tags are names or whole numbers\n\
             help: Rust reads `{text}` as one number; write a name or a whole number"
        ),
    };
    Error::new(float.span(), message)
}

impl DiagnosticParse for HtmlNameFragment {
    fn diagnostic_parse(input: ParseStream, _: &mut Vec<Diagnostic>) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if lookahead.peek(Ident::peek_any) {
            input
                .call(Ident::parse_any)
                .map(|ident| Self::Ident(Tok::new(ident)))
        } else if lookahead.peek(LitInt) && !input.peek(Minus) {
            // `syn` reads `-` and a number as one literal without the source between them;
            // in a name the `-` is a separator after an empty fragment.
            tok(input).map(Self::LitInt)
        } else if lookahead.peek(LitStr) {
            tok(input).map(Self::LitStr)
        } else if lookahead.peek(Minus) || lookahead.peek(Colon) {
            Ok(Self::Empty)
        } else {
            Err(lookahead.error())
        }
    }
}

impl DiagnosticParse for HtmlLit {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if !lookahead.peek(Lit) {
            return Err(lookahead.error());
        }

        let lit: Lit = input.parse()?;
        let message = match &lit {
            Lit::Str(_) => None,
            Lit::Int(lit) => Some(format!(r#"literal must be double-quoted: `"{lit}"`"#)),
            Lit::Float(lit) => Some(format!(r#"literal must be double-quoted: `"{lit}"`"#)),
            Lit::Char(lit) => Some(format!(
                r#"literal must be double-quoted: `"{}"`"#,
                lit.value()
            )),
            // Reported by `Attribute` with more information.
            Lit::Bool(_) => None,
            _ => Some("expected string".to_owned()),
        };
        if let Some(message) = message {
            diagnostics.push(Diagnostic::new(lit.span(), message));
        }

        Ok(Self { lit: rust(lit) })
    }
}

impl DiagnosticParse for HtmlNamePunct {
    fn diagnostic_parse(input: ParseStream, _: &mut Vec<Diagnostic>) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if lookahead.peek(Colon) {
            tok(input).map(Self::Colon)
        } else if lookahead.peek(Minus) {
            tok(input).map(Self::Hyphen)
        } else {
            Err(lookahead.error())
        }
    }
}

impl DiagnosticParse for Toggler {
    fn diagnostic_parse(input: ParseStream, _: &mut Vec<Diagnostic>) -> syn::Result<Self> {
        let content;
        let bracket = bracketed!(content in input);
        let cond = rust_code(&content, Expr::parse)?;
        expect_empty(&content, "]")?;
        Ok(Self {
            bracket: Delim::new(bracket),
            cond,
        })
    }
}

impl<E: MaybeElement> DiagnosticParse for ControlFlow<E> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let at = tok(input)?;
        let lookahead = input.lookahead1();

        let kind = if lookahead.peek(If) {
            ControlFlowKind::If(input.diagnostic_parse(diagnostics)?)
        } else if lookahead.peek(For) {
            ControlFlowKind::For(input.diagnostic_parse(diagnostics)?)
        } else if lookahead.peek(While) {
            ControlFlowKind::While(input.diagnostic_parse(diagnostics)?)
        } else if lookahead.peek(Match) {
            ControlFlowKind::Match(input.diagnostic_parse(diagnostics)?)
        } else if lookahead.peek(Let) {
            ControlFlowKind::Let(rust_code(input, let_statement)?)
        } else {
            return Err(lookahead.error());
        };

        Ok(Self { at, kind })
    }
}

fn let_statement(input: ParseStream) -> syn::Result<Local> {
    let span = input.span();
    match input.parse()? {
        Stmt::Local(local) => Ok(local),
        _ => Err(Error::new(span, "expected a `let` statement")),
    }
}

impl<E: MaybeElement> DiagnosticParse for IfExpr<E> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        Ok(Self {
            if_token: tok(input)?,
            cond: rust_code(input, Expr::parse_without_eager_brace)?,
            then_branch: input.diagnostic_parse(diagnostics)?,
            else_branch: {
                if input.peek(At) && input.peek2(Else) {
                    Some((
                        tok(input)?,
                        tok(input)?,
                        input.diagnostic_parse(diagnostics)?,
                    ))
                } else {
                    None
                }
            },
        })
    }
}

impl<E: MaybeElement> DiagnosticParse for IfOrBlock<E> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let lookahead = input.lookahead1();

        if lookahead.peek(If) {
            input.diagnostic_parse(diagnostics).map(Self::If)
        } else if lookahead.peek(Brace) {
            input.diagnostic_parse(diagnostics).map(Self::Block)
        } else {
            Err(lookahead.error())
        }
    }
}

impl<E: MaybeElement> DiagnosticParse for ForExpr<E> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        Ok(Self {
            for_token: tok(input)?,
            pat: rust_code(input, Pat::parse_multi_with_leading_vert)?,
            in_token: tok(input)?,
            expr: rust_code(input, Expr::parse_without_eager_brace)?,
            body: input.diagnostic_parse(diagnostics)?,
        })
    }
}

impl<E: MaybeElement> DiagnosticParse for WhileExpr<E> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        Ok(Self {
            while_token: tok(input)?,
            cond: rust_code(input, Expr::parse_without_eager_brace)?,
            body: input.diagnostic_parse(diagnostics)?,
        })
    }
}

impl<E: MaybeElement> DiagnosticParse for MatchExpr<E> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        let match_token = tok(input)?;
        let expr = rust_code(input, Expr::parse_without_eager_brace)?;

        let content;
        let brace = braced!(content in input);

        let mut arms = Vec::new();
        while !content.is_empty() {
            arms.push(content.diagnostic_parse(diagnostics)?);
        }

        Ok(Self {
            match_token,
            expr,
            brace: Delim::new(brace),
            arms,
        })
    }
}

/// The body of a match arm. An error in it fails the whole `@match`, which [`Markups`]
/// recovers from. Only a [`glued_suffix`] is recovered here: it needs the failed element,
/// which [`Markups`] does not see.
fn arm_body<E: MaybeElement>(
    input: ParseStream,
    diagnostics: &mut Vec<Diagnostic>,
) -> syn::Result<Markup<E>> {
    let fork = input.fork();
    match markup_in_block(&fork, diagnostics) {
        Ok(markup) => {
            input.advance_to(&fork);
            Ok(markup)
        }
        Err(error) => {
            let Some(diagnostic) = glued_suffix(input, fork.cursor()) else {
                return Err(error);
            };
            diagnostics.push(diagnostic);
            Ok(Markup::Error(skip_failed_markup(
                input,
                fork.cursor(),
                true,
            )?))
        }
    }
}

impl<E: MaybeElement> DiagnosticParse for MatchArm<E> {
    fn diagnostic_parse(
        input: ParseStream,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> syn::Result<Self> {
        Ok(Self {
            pat: rust_code(input, Pat::parse_multi_with_leading_vert)?,
            guard: {
                if input.peek(If) {
                    Some((tok(input)?, rust_code(input, Expr::parse)?))
                } else {
                    None
                }
            },
            fat_arrow: tok(input)?,
            body: arm_body(input, diagnostics)?,
            comma: if input.peek(Comma) {
                Some(tok(input)?)
            } else {
                None
            },
        })
    }
}
