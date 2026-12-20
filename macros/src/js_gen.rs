//! Code generation for `js!`: the parsed block to calls of `::locksley::js`.
//!
//! Every node expands to an expression of type `::locksley::js::Js<K>`. Nothing is
//! passed as JavaScript text: string literals and `#name` go to `lit_str` (JSON
//! encoded by the runtime), numbers and booleans as typed values, `evt`/`el` members and
//! backend actions as enum variants whose text the runtime writes. Signals, Rust values,
//! routes and app functions are calls whose bounds carry the kind rules, so rustc checks
//! them. Generated tokens carry the span of the source token they come from (the first
//! one, as stable proc macros cannot join spans), so errors point into the template.
//!
//! Where the check pass has reported an error (an unknown member, a block in a value
//! attribute, an empty `if` body), the node expands to `::locksley::js::error`: of kind
//! `Any` in value positions (it satisfies every value rule) and `Stmts` in statement
//! positions, so the check's message is the only one.

use std::cell::RefCell;

use locksley_syntax::{
    ast::{IdRefItem, IdRefValue},
    js::{
        self, JsBinOp, JsBlock, JsCall, JsCallArgs, JsElse, JsExpr, JsIf, JsMember, JsMode,
        JsSignal, JsSignalTarget, JsStmt, MemberKind,
    },
    names::{self, NameKind},
};
use proc_macro2::{Ident, Literal, Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::{Lit, spanned::Spanned};

use crate::family;

/// The generator: collects the `const _` checks of literal ids (`#name`), which the
/// caller places outside any closure.
pub(crate) struct JsGenerator {
    pub(crate) checks: RefCell<TokenStream>,
}

/// The span of a node's first token.
fn first_span(expr: &JsExpr) -> Span {
    match expr {
        JsExpr::Ternary(ternary) => first_span(&ternary.cond),
        JsExpr::Binary(binary) => first_span(&binary.left),
        JsExpr::Not { bang, .. } => bang.token.span,
        JsExpr::Member(member) => first_span(&member.receiver),
        JsExpr::Signal(signal) => signal.dollar.token.span,
        JsExpr::Id(item) => item.pound.token.span,
        JsExpr::Lit(lit) => lit.token.span(),
        JsExpr::Null(ident) | JsExpr::Object(ident) => ident.token.span(),
        JsExpr::Call(call) => call.at.token.span,
        JsExpr::Splice { expr, .. } | JsExpr::Rust(expr) => expr.node.span(),
    }
}

/// The span of a value's most telling token for a kind error: the operator of a binary
/// expression, else its first token.
fn operand_span(expr: &JsExpr) -> Span {
    match expr {
        JsExpr::Signal(JsSignal {
            target: JsSignalTarget::Name(name),
            ..
        }) => name.token.span(),
        _ => first_span(expr),
    }
}

/// `::locksley::js::lit_str("text")`: a string literal, JSON-encoded by the runtime.
fn lit_str(text: &str, span: Span) -> TokenStream {
    quote_spanned!(span=> ::locksley::js::lit_str(#text))
}

/// A member of the `evt`/`el` table: the runtime function of its kind and the enum
/// variant named after it (`pointerType` -> `EvtStr::PointerType`). The runtime writes
/// the text.
fn table_member(owner: &str, name: &str, kind: MemberKind, span: Span) -> TokenStream {
    let (function, enumeration) = match (owner, kind) {
        ("evt", MemberKind::Str) => ("evt_str", "EvtStr"),
        ("evt", MemberKind::Num) => ("evt_num", "EvtNum"),
        ("evt", MemberKind::Bool) => ("evt_bool", "EvtBool"),
        _ => ("effect", "Effect"),
    };
    let mut variant = String::new();
    let mut chars = name.chars();
    if let Some(first) = chars.next() {
        variant.extend(first.to_uppercase());
        variant.extend(chars);
    }
    let function = Ident::new(function, span);
    let enumeration = Ident::new(enumeration, span);
    let variant = Ident::new(&variant, span);
    quote_spanned!(span=> ::locksley::js::#function(::locksley::js::#enumeration::#variant))
}

/// What a value with an error (reported by the check) expands to: kind `Any`, which
/// satisfies every value rule.
fn error(span: Span) -> TokenStream {
    quote_spanned!(span=> ::locksley::js::error::<::locksley::js::Any>())
}

/// What a statement with an error expands to: kind `Stmts`, as statement positions
/// (`if_`, `if_else`, `seq`) need.
fn error_stmts(span: Span) -> TokenStream {
    quote_spanned!(span=> ::locksley::js::error::<::locksley::js::Stmts>())
}

impl JsGenerator {
    pub(crate) fn new() -> Self {
        Self {
            checks: RefCell::new(TokenStream::new()),
        }
    }

    /// A whole block in `mode`: a single value in value mode (and standalone when the
    /// block is one value), statements otherwise.
    pub(crate) fn block(&self, block: &JsBlock, mode: JsMode) -> TokenStream {
        let single_value = js::is_single_value(block);
        match mode {
            JsMode::Value => match block.stmts.first() {
                Some(item) if single_value => match &item.stmt {
                    JsStmt::Expr(expr) => self.value(expr),
                    _ => error(Span::call_site()),
                },
                // Reported by the check (`takes one value, not statements`).
                _ => error(Span::call_site()),
            },
            JsMode::Standalone if single_value => match &block.stmts[0].stmt {
                JsStmt::Expr(expr) => self.value(expr),
                _ => error(Span::call_site()),
            },
            JsMode::Statements if block.stmts.len() == 1 => match &block.stmts[0].stmt {
                // A single JavaScript expression keeps its kind (any kind runs).
                JsStmt::Expr(expr) if !is_rust(expr) => self.value(expr),
                stmt => self.stmt(stmt),
            },
            _ => self.stmts(block),
        }
    }

    /// The statements of a block as one `Js<Stmts>`.
    fn stmts(&self, block: &JsBlock) -> TokenStream {
        match block.stmts.as_slice() {
            // Reported by the check (an empty `if` body).
            [] => error_stmts(Span::call_site()),
            [item] => self.stmt(&item.stmt),
            items => {
                let stmts = items.iter().map(|item| self.stmt(&item.stmt));
                quote!(::locksley::js::seq([#(#stmts),*]))
            }
        }
    }

    /// One statement as a `Js<Stmts>`.
    fn stmt(&self, stmt: &JsStmt) -> TokenStream {
        match stmt {
            JsStmt::If(js_if) => self.js_if(js_if),
            JsStmt::Assign { target, eq, value } => {
                let span = eq.token.spans[0];
                let signal = self.signal_ref(target);
                let value = self.value(value);
                quote_spanned!(span=> ::locksley::js::assign(#signal, #value))
            }
            JsStmt::Expr(expr) if is_rust(expr) => {
                let span = first_span(expr);
                let value = rust_expr(expr);
                quote_spanned!(span=> ::locksley::js::stmt(&(#value)))
            }
            JsStmt::Expr(expr) => {
                let span = first_span(expr);
                let value = self.value(expr);
                quote_spanned!(span=> ::locksley::js::expr_stmt(#value))
            }
            JsStmt::Error(_) => error_stmts(Span::call_site()),
        }
    }

    fn js_if(&self, js_if: &JsIf) -> TokenStream {
        let span = js_if.if_token.token.span;
        let cond = self.value(&js_if.cond);
        let then = self.stmts(&js_if.then_branch.block);
        match &js_if.else_branch {
            None => quote_spanned!(span=> ::locksley::js::if_(#cond, #then)),
            Some((_, branch)) => {
                let otherwise = match &**branch {
                    JsElse::If(js_if) => self.js_if(js_if),
                    JsElse::Block(braced) => self.stmts(&braced.block),
                };
                quote_spanned!(span=> ::locksley::js::if_else(#cond, #then, #otherwise))
            }
        }
    }

    /// `&signal::name` or `&(expr)`: the signal operand of `signal()` and `assign()`.
    fn signal_ref(&self, signal: &JsSignal) -> TokenStream {
        match &signal.target {
            JsSignalTarget::Name(name) => {
                let span = name.token.span();
                let module = Ident::new("signal", span);
                let name = &name.token;
                quote_spanned!(span=> &#module::#name)
            }
            JsSignalTarget::Splice { expr, .. } => {
                let span = expr.node.span();
                let expr = &expr.node;
                quote_spanned!(span=> &(#expr))
            }
        }
    }

    /// A value as a `Js<K>`.
    pub(crate) fn value(&self, expr: &JsExpr) -> TokenStream {
        match expr {
            JsExpr::Ternary(ternary) => {
                let span = ternary.question.token.span;
                let cond = self.value(&ternary.cond);
                let then = self.value(&ternary.then);
                let otherwise = self.value(&ternary.otherwise);
                quote_spanned!(span=> ::locksley::js::cond(#cond, #then, #otherwise))
            }
            JsExpr::Binary(binary) => {
                let function = match &binary.op {
                    JsBinOp::Or(_) => "or",
                    JsBinOp::And(_) => "and",
                    JsBinOp::Eq(_) => "eq",
                    JsBinOp::Ne(_) => "ne",
                    JsBinOp::Lt(_) => "lt",
                    JsBinOp::Gt(_) => "gt",
                    JsBinOp::Le(_) => "le",
                    JsBinOp::Ge(_) => "ge",
                };
                let span = binary.op.span();
                let function = Ident::new(function, span);
                let left = self.value(&binary.left);
                let right = self.value(&binary.right);
                quote_spanned!(span=> ::locksley::js::#function(#left, #right))
            }
            JsExpr::Not { bang, expr } => {
                let span = bang.token.span;
                let expr = self.value(expr);
                quote_spanned!(span=> ::locksley::js::not(#expr))
            }
            JsExpr::Member(member) => self.member(member),
            JsExpr::Signal(signal) => {
                let span = operand_span(expr);
                let signal = self.signal_ref(signal);
                quote_spanned!(span=> ::locksley::js::signal(#signal))
            }
            JsExpr::Id(item) => self.id(item),
            JsExpr::Lit(lit) => {
                let span = lit.token.span();
                match &lit.token {
                    Lit::Str(string) => lit_str(&string.value(), span),
                    // The parser accepts only magnitudes up to 2^53.
                    Lit::Int(int) => match int.base10_parse::<i64>() {
                        Ok(value) => {
                            let value = Literal::i64_unsuffixed(value);
                            quote_spanned!(span=> ::locksley::js::lit_int(#value))
                        }
                        Err(_) => error(span),
                    },
                    Lit::Float(float) => match float.base10_parse::<f64>() {
                        Ok(value) if value.is_finite() => {
                            let value = Literal::f64_unsuffixed(value);
                            quote_spanned!(span=> ::locksley::js::lit_float(#value))
                        }
                        // Reported by the parser (not a finite number).
                        _ => error(span),
                    },
                    Lit::Bool(boolean) => {
                        let value = boolean.value;
                        quote_spanned!(span=> ::locksley::js::lit_bool(#value))
                    }
                    _ => error(span),
                }
            }
            JsExpr::Null(null) => {
                let span = null.token.span();
                quote_spanned!(span=> ::locksley::js::null())
            }
            JsExpr::Object(object) => error(object.token.span()),
            JsExpr::Call(call) => self.call(call),
            JsExpr::Splice { expr, .. } | JsExpr::Rust(expr) => {
                let span = expr.node.span();
                let expr = &expr.node;
                quote_spanned!(span=> ::locksley::js::rust(&(#expr)))
            }
        }
    }

    fn member(&self, member: &JsMember) -> TokenStream {
        let span = member.name.token.span();
        let name = member.name.token.to_string();
        let (owner, table) = js::members_of(&member.receiver);
        let Some(spec) = table.iter().find(|spec| spec.name == name) else {
            return error(span);
        };
        let given = member.args.as_ref().map(|args| args.args.len());
        if given != spec.args {
            return error(span);
        }
        if let JsExpr::Object(_) = member.receiver {
            return table_member(owner, spec.name, spec.kind, span);
        }
        let receiver = self.value(&member.receiver);
        let function = match name.as_str() {
            "trim" => "trim",
            "length" => "length",
            "startsWith" => "starts_with",
            "endsWith" => "ends_with",
            "includes" => "includes",
            _ => return error(span),
        };
        let function = Ident::new(function, span);
        let args = member
            .args
            .iter()
            .flat_map(|args| args.args.iter())
            .map(|arg| self.value(arg));
        quote_spanned!(span=> ::locksley::js::#function(#receiver #(, #args)*))
    }

    fn id(&self, item: &IdRefItem) -> TokenStream {
        let span = item.pound.token.span;
        match &item.value {
            IdRefValue::Name(name) => {
                let Some(plain) = name.plain() else {
                    // A family: the call of its function (nothing for one the check reports).
                    return match family::call(name) {
                        Some(call) => quote_spanned!(span=> ::locksley::js::id(&(#call))),
                        None => error(span),
                    };
                };
                let name = &plain;
                let text = match names::classify(name) {
                    NameKind::Checked(text) => {
                        if let Some(constant) = names::const_name(&text) {
                            let name_span = names::first_span(name);
                            let constant = Ident::new(&constant, name_span);
                            let module = Ident::new("id", name_span);
                            self.checks.borrow_mut().extend(quote_spanned! {name_span=>
                                const _: () = ::locksley::macro_private::check_id(#module::#constant, #text);
                            });
                        }
                        text
                    }
                    NameKind::Quoted => name.to_string(),
                    // Reported by the check.
                    NameKind::Uncheckable(_) | NameKind::Mixed(_) => return error(span),
                };
                lit_str(&text, span)
            }
            IdRefValue::Splice { expr, .. } => {
                let span = expr.node.span();
                let expr = &expr.node;
                quote_spanned!(span=> ::locksley::js::id(&(#expr)))
            }
        }
    }

    fn call(&self, call: &JsCall) -> TokenStream {
        let span = call.name.token.span();
        let name = call.name.token.to_string();
        match &call.args {
            JsCallArgs::Backend { route, option } => {
                let send = match option {
                    Some(option) if option.value.token == "none" => "None",
                    Some(option) if option.value.token == "all" => "All",
                    None if name != "get" => "All",
                    // Reported by the check.
                    _ => return error(span),
                };
                let send = Ident::new(send, span);
                let action = match name.as_str() {
                    "get" => "Get",
                    "post" => "Post",
                    "put" => "Put",
                    "patch" => "Patch",
                    _ => "Delete",
                };
                let action = Ident::new(action, span);
                let route_span = route.node.span();
                let route = &route.node;
                let route = quote_spanned!(route_span=> &(#route));
                quote_spanned!(span=> ::locksley::js::backend(::locksley::js::Action::#action, #route, ::locksley::js::Send::#send))
            }
            JsCallArgs::Function(args) => {
                if js::OTHER_DATASTAR_ACTIONS.contains(&name.as_str()) {
                    return error(span);
                }
                let module = Ident::new("action", span);
                let function = &call.name.token;
                let args = args.iter().map(|arg| self.value(arg));
                // The parentheses keep their own span, so rustc's arity help ("remove the
                // extra argument", "provide the argument") edits the arguments, not the name.
                let mut parens = proc_macro2::Group::new(
                    proc_macro2::Delimiter::Parenthesis,
                    quote!(#(#args),*),
                );
                parens.set_span(call.paren.token.span.join());
                quote_spanned!(span=> ::locksley::js::call(#module::#function #parens))
            }
        }
    }
}

/// Whether a value is a Rust value (a chain or a splice), which in statement position
/// must be a statement.
fn is_rust(expr: &JsExpr) -> bool {
    matches!(expr, JsExpr::Splice { .. } | JsExpr::Rust(_))
}

/// The Rust expression of a Rust value.
fn rust_expr(expr: &JsExpr) -> TokenStream {
    match expr {
        JsExpr::Splice { expr, .. } | JsExpr::Rust(expr) => {
            let node = &expr.node;
            quote!(#node)
        }
        _ => TokenStream::new(),
    }
}
