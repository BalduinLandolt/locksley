//! Code generation for `js!`: the parsed block to calls of `::locksley::js`.
//!
//! Every node expands to an expression of type `::locksley::js::Js<K>`. Nothing is
//! passed as JavaScript text: string literals and `#name` go to `lit_str` (JSON
//! encoded by the runtime), numbers and booleans as typed values, members as paths of
//! runtime functions and backend actions as enum variants, whose text the runtime writes.
//! Signals, Rust values, routes and app functions are calls whose bounds carry the kind
//! rules, so rustc checks them. Generated tokens carry the span of the source token they
//! come from (the first one, as stable proc macros cannot join spans), so errors point
//! into the template.
//!
//! Where the check pass has reported an error (an unknown member, a block in a value
//! attribute, an empty `if` body), the node expands to `::locksley::js::error`: of kind
//! `Any` in value positions (it satisfies every value rule), `Stmts` in statement
//! positions and `Filter` for a filter, so the check's message is the only one.

use std::cell::RefCell;

use locksley_syntax::{
    ast::{HtmlName, IdRefItem, IdRefValue, Tok},
    js::{
        self, BackendCancellation, BackendRetry, BackendSend, JsBinOp, JsBlock, JsCall, JsCallArgs,
        JsData, JsElse, JsExpr, JsFilter, JsFilterValue, JsIf, JsMember, JsMode, JsObject,
        JsSignal, JsSignalList, JsSignalTarget, JsStmt,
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

/// What a filter with an error expands to: kind `Filter`, which its attributes need.
fn error_filter() -> TokenStream {
    quote!(::locksley::js::error::<::locksley::js::Filter>())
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
        if let (JsMode::Filter | JsMode::Standalone, Some(filter)) =
            (mode, js::single_filter(block))
        {
            return self.filter(filter);
        }
        let single_value = js::is_single_value(block);
        match mode {
            JsMode::Filter => match &block.stmts[0].stmt {
                JsStmt::Expr(expr) if js::is_rust_value(block) => self.value(expr),
                // Reported by the check (`takes one filter`).
                _ => error_filter(),
            },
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
            // A filter here is reported by the check.
            JsStmt::Filter(_) | JsStmt::Error(_) => error_stmts(Span::call_site()),
        }
    }

    fn filter(&self, filter: &JsFilter) -> TokenStream {
        // Errors are reported by the check.
        let Ok(parts) = js::filter_parts(filter) else {
            return error_filter();
        };
        let part = |value: Option<&JsFilterValue>| match value {
            None => quote!(::core::option::Option::None),
            Some(JsFilterValue::Signals(list)) => {
                let names = self.signal_names(list);
                quote!(::core::option::Option::Some(::locksley::js::filter_signals([#(#names),*])))
            }
            Some(JsFilterValue::Pattern(value)) => {
                let (pattern, span) = match value {
                    JsExpr::Lit(Tok {
                        token: Lit::Str(pattern),
                        ..
                    }) => {
                        // Without its suffix, which the check reports.
                        let text = pattern.value();
                        (quote!(#text), pattern.span())
                    }
                    value => (rust_expr(value), first_span(value)),
                };
                quote_spanned! {span=>
                    ::core::option::Option::Some(::locksley::js::filter_pattern(&(#pattern)))
                }
            }
        };
        let include = part(parts.include);
        let exclude = part(parts.exclude);
        quote!(::locksley::js::filter(#include, #exclude))
    }

    fn signal_names(&self, list: &JsSignalList) -> Vec<TokenStream> {
        list.signals
            .iter()
            .map(|signal| {
                let span = signal.dollar.token.span();
                let signal = self.signal_ref(signal);
                quote_spanned!(span=> ::locksley::js::signal_name(#signal))
            })
            .collect()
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
            JsExpr::Id(item) => self
                .id(item, "lit_str", "id")
                .unwrap_or_else(|| error(item.pound.token.span)),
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
        let (_, table) = js::members_of(&member.receiver);
        let Some(spec) = table.iter().find(|spec| spec.name == name) else {
            return error(span);
        };
        let given = member.args.as_ref().map(|args| args.args.len());
        if given != spec.args {
            return error(span);
        }
        // The runtime function named after the member, in the module of its receiver.
        let (module, receiver) = match &member.receiver {
            JsExpr::Object(object) => (object.token.to_string(), None),
            receiver => ("string".to_owned(), Some(self.value(receiver))),
        };
        let module = Ident::new(&module, span);
        let function = Ident::new(spec.name, span);
        let args = member
            .args
            .iter()
            .flat_map(|args| args.args.iter())
            .map(|arg| self.value(arg));
        let args = receiver.into_iter().chain(args);
        quote_spanned!(span=> ::locksley::js::#module::#function(#(#args),*))
    }

    /// An id: a literal one goes to the runtime function `literal` as its text, any other
    /// to `value` as a reference. `None` for an id the check reports.
    fn id(&self, item: &IdRefItem, literal: &str, value: &str) -> Option<TokenStream> {
        let span = item.pound.token.span;
        let (expr, span) = match &item.value {
            IdRefValue::Name(name) => match name.plain() {
                Some(name) => {
                    let text = self.literal_id(&name)?;
                    let function = Ident::new(literal, span);
                    return Some(quote_spanned!(span=> ::locksley::js::#function(#text)));
                }
                None => (family::call(name)?, span),
            },
            IdRefValue::Splice { expr, .. } => {
                let expr = &expr.node;
                (quote!(#expr), expr.span())
            }
        };
        let function = Ident::new(value, span);
        Some(quote_spanned!(span=> ::locksley::js::#function(&(#expr))))
    }

    /// The text of a literal id, with the `const` check of one that is declared (and the
    /// `let _` that `Generator::check_name` explains). `None` for a name the check reports.
    fn literal_id(&self, name: &HtmlName) -> Option<String> {
        match names::classify(name) {
            NameKind::Checked(text) => {
                if let Some(constant) = names::const_name(&text) {
                    let span = names::first_span(name);
                    let constant = Ident::new(&constant, span);
                    let module = Ident::new("id", span);
                    self.checks.borrow_mut().extend(quote_spanned! {span=>
                        const _: () = ::locksley::macro_private::check_id(#module::#constant, #text);
                        let _ = #module::#constant;
                    });
                }
                Some(text)
            }
            NameKind::Quoted => Some(name.to_string()),
            NameKind::Unlexable(_) | NameKind::Uncheckable(_) | NameKind::Mixed(_) => None,
        }
    }

    fn payload(&self, data: &JsData) -> TokenStream {
        match data {
            JsData::Value(value) => {
                let span = operand_span(value);
                let value = self.value(value);
                quote_spanned!(span=> ::locksley::js::payload(#value))
            }
            JsData::Object(object) => Self::object(object, |data| self.payload(data)),
        }
    }

    fn object(object: &JsObject, value: impl Fn(&JsData) -> TokenStream) -> TokenStream {
        let fields = object.fields.iter().map(|field| {
            let name = field.name.text();
            let value = value(&field.value);
            quote_spanned!(field.name.span()=> (#name, #value))
        });
        quote_spanned!(object.brace.token.span.open()=> ::locksley::js::object([#(#fields),*]))
    }

    fn call(&self, call: &JsCall) -> TokenStream {
        let span = call.name.token.span();
        let name = call.name.token.to_string();
        match &call.args {
            JsCallArgs::Backend { route, options } => {
                // Errors are reported by the check.
                let Ok(options) = js::backend_options(&call.name.token, options) else {
                    return error(span);
                };
                let send = match options.send {
                    BackendSend::AllSignals => quote_spanned!(span=> All),
                    BackendSend::NoSignals => quote_spanned!(span=> None),
                    BackendSend::Signals(list) => {
                        let names = self.signal_names(list);
                        quote_spanned!(span=> signals([#(#names),*]))
                    }
                    BackendSend::Form(None) => {
                        quote_spanned!(span=> Form(::core::option::Option::None))
                    }
                    BackendSend::Form(Some(item)) => {
                        let Some(form) = self.id(item, "form_name", "form_id") else {
                            return error(span);
                        };
                        quote_spanned!(span=> Form(::core::option::Option::Some(#form)))
                    }
                    BackendSend::Payload(data) => {
                        let payload = self.payload(data);
                        quote_spanned!(span=> Payload(#payload))
                    }
                };
                let mut written = quote_spanned! {span=>
                    ::locksley::js::Options::new(::locksley::js::Send::#send)
                };
                if let Some(headers) = options.headers {
                    let headers = Self::object(headers, |data| match data {
                        JsData::Value(value) => {
                            let span = operand_span(value);
                            let value = self.value(value);
                            quote_spanned!(span=> ::locksley::js::header(#value))
                        }
                        // Reported by the check.
                        JsData::Object(object) => error(object.brace.token.span.open()),
                    });
                    written.extend(quote_spanned!(span=> .headers(#headers)));
                }
                if let Some(value) = options.open_when_hidden {
                    let value = self.value(value);
                    written.extend(quote_spanned!(span=> .open_when_hidden(#value)));
                }
                let cancellation = match options.cancellation {
                    BackendCancellation::Auto => None,
                    BackendCancellation::Cleanup => Some("Cleanup"),
                    BackendCancellation::Disabled => Some("Disabled"),
                };
                if let Some(cancellation) = cancellation {
                    let cancellation = Ident::new(cancellation, span);
                    written.extend(quote_spanned! {span=>
                        .request_cancellation(::locksley::js::Cancellation::#cancellation)
                    });
                }
                let retry = match options.retry {
                    BackendRetry::Auto => None,
                    BackendRetry::Error => Some("Error"),
                    BackendRetry::Always => Some("Always"),
                    BackendRetry::Never => Some("Never"),
                };
                if let Some(retry) = retry {
                    let retry = Ident::new(retry, span);
                    written.extend(quote_spanned!(span=> .retry(::locksley::js::Retry::#retry)));
                }
                for (method, value) in [
                    ("retry_interval", options.retry_interval),
                    ("retry_scaler", options.retry_scaler),
                    ("retry_max_wait", options.retry_max_wait),
                    ("retry_max_count", options.retry_max_count),
                ] {
                    if let Some(value) = value {
                        let method = Ident::new(method, span);
                        let value = self.value(value);
                        written.extend(quote_spanned!(span=> .#method(#value)));
                    }
                }
                let action = match name.as_str() {
                    "get" => "Get",
                    "post" => "Post",
                    "put" => "Put",
                    "patch" => "Patch",
                    "query" => "Query",
                    "delete" => "Delete",
                    // `BACKEND_ACTIONS` made this a backend action.
                    other => unreachable!("no code for the backend action `@{other}`"),
                };
                let action = Ident::new(action, span);
                let route_span = route.node.span();
                let route = &route.node;
                let route = quote_spanned! {route_span=>
                    ::locksley::macro_private::look_through(&(#route)).route_or_written()
                };
                let import = quote!(
                    use ::locksley::macro_private::RouteOrWritten as _;
                );
                quote_spanned!(span=> {
                    #import
                    ::locksley::js::backend(
                        ::locksley::js::Action::#action,
                        #route,
                        #written
                    )
                })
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
