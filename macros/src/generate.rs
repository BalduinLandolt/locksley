// Derived from maud_macros-0.28.0/src/generate.rs.

//! Code generation: turns the template AST into statements that write to an `Output`.
//!
//! A straight port of Maud's generator over the `locksley-syntax` AST. Static text is
//! merged into one `push_already_escaped` call per run (the [`Builder`]). Nodes the
//! parser could not parse ([`Markup::Error`]) generate nothing; their diagnostics are
//! emitted separately.

use std::cell::{Cell, RefCell};

use locksley_syntax::{
    ast::{
        Attribute, AttributeType, Block, ControlFlow, ControlFlowKind, Delim, Element, ElementBody,
        ElementId, ForExpr, HtmlName, HtmlNameOrMarkup, IdName, IdRefItem, IdRefValue, IfExpr,
        IfOrBlock, JsMacro, Markup, Markups, MatchArm, MatchExpr, Toggler, WhileExpr,
    },
    check::CheckOptions,
    datastar::{self, DATASTAR, ValueKind},
    names::{self, NameKind, RawTextElement, TextContext, ValueRule},
    url,
};
use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, quote, quote_spanned};
use syn::{Expr, Local, parse_quote, parse_quote_spanned, spanned::Spanned, token::Brace};

use crate::{escape, family, js_gen::JsGenerator};

/// Generated code: the statements (or the whole output as a string literal, for a
/// static template) and the `const _` check items for literal classes and ids, which the
/// caller places in the expansion block (outside any closure).
pub(crate) struct Generated<T> {
    pub(crate) output: T,
    pub(crate) checks: TokenStream,
}

pub(crate) fn generate(
    markups: Markups<Element>,
    output_ident: Ident,
    options: &CheckOptions,
) -> Generated<TokenStream> {
    let mut build = Builder::new(output_ident.clone());
    let generator = Generator::new(output_ident, options);
    generator.markups(markups, &mut build);
    Generated {
        output: build.finish(),
        checks: generator.checks.into_inner(),
    }
}

pub(crate) fn generate_maybe_string_literal(
    markups: Markups<Element>,
    output_ident: Ident,
    options: &CheckOptions,
) -> Generated<Result<String, TokenStream>> {
    let mut build = Builder::new(output_ident.clone());
    let generator = Generator::new(output_ident, options);
    generator.markups(markups, &mut build);
    Generated {
        output: build.finish_maybe_string_literal(),
        checks: generator.checks.into_inner(),
    }
}

/// Which constant module a checked name refers to.
#[derive(Clone, Copy)]
enum Checked {
    Class,
    Id,
}

struct Generator {
    output_ident: Ident,
    /// The checks of literal classes and ids against their constants.
    checks: RefCell<TokenStream>,
    /// Datastar values render through the value trait helpers.
    datastar: bool,
    /// Inside an attribute value or a class splice: splices are text, never markup.
    in_attr_value: Cell<bool>,
    /// How the text of the current markup is written.
    context: Cell<TextContext>,
}

impl Generator {
    fn new(output_ident: Ident, options: &CheckOptions) -> Generator {
        Generator {
            output_ident,
            checks: RefCell::new(TokenStream::new()),
            datastar: options.datastar,
            in_attr_value: Cell::new(false),
            context: Cell::new(TextContext::default()),
        }
    }

    fn in_attr_value<R>(&self, generate: impl FnOnce() -> R) -> R {
        let outer = self.in_attr_value.replace(true);
        let result = generate();
        self.in_attr_value.set(outer);
        result
    }

    /// The `macro_private` helper a spliced value of the attribute `name` goes through:
    /// `datastar_expression` and the like for a Datastar attribute whose kind has a value
    /// trait, `datastar_text` (any `Display`, escaped) for `data-nonce` and
    /// `data-preserve-attr`. `None` for other attributes, quoted names and names the table
    /// does not know (those are check errors).
    fn value_helper(&self, name: &HtmlName) -> Option<&'static str> {
        if !self.datastar || names::is_unchecked_attribute(name) {
            return None;
        }
        let text = name.to_string();
        match datastar::value_kind(&DATASTAR, &text)? {
            ValueKind::Statement => Some("datastar_statement"),
            ValueKind::Condition => Some("datastar_condition"),
            ValueKind::Text => Some("datastar_text_value"),
            ValueKind::Value if datastar::is_aria_state(&DATASTAR, &text) => Some("datastar_aria"),
            ValueKind::Value => Some("datastar_attr_value"),
            ValueKind::Filter => Some("datastar_filter"),
            ValueKind::Expression => Some("datastar_expression"),
            ValueKind::SignalName => Some("datastar_signal_name"),
            ValueKind::Signals => Some("datastar_signals"),
            ValueKind::Nonce | ValueKind::AttributeNames => Some("datastar_text"),
        }
    }

    /// `attr=js!{ .. }`: the value through the attribute's helper, in the attribute's
    /// mode. Nothing is generated where the check reports the value (no `datastar`
    /// option, not a Datastar attribute, a kind without a `js!` form, an empty block).
    fn js_attr(&self, name: &HtmlName, js: &JsMacro, build: &mut Builder) {
        let Some(helper) = self.value_helper(name) else {
            return;
        };
        let text = name.to_string();
        let Some(kind) = datastar::value_kind(&DATASTAR, &text) else {
            return;
        };
        if !kind.takes_js() || js.block.stmts.is_empty() {
            return;
        }
        let generator = JsGenerator::new();
        let value = generator.block(&js.block, kind.js_mode());
        self.checks
            .borrow_mut()
            .extend(generator.checks.into_inner());
        let span = js.name.token.span();
        let output_ident = &self.output_ident;
        let helper = Ident::new(helper, span);
        build.push_str(" ");
        self.name(&text, build);
        build.push_str("=\"");
        build.push_tokens(quote_spanned! {span=>
            ::locksley::macro_private::#helper(&mut #output_ident, &(#value));
        });
        build.push_str("\"");
    }

    /// `attr=$name`: the name as static text, and a check that `signal::name` exists (with a
    /// `let _`, see [`Self::check_name`]).
    fn signal_attr(&self, name: &HtmlName, signal: &Ident, build: &mut Builder) {
        let text = signal.to_string();
        if self.datastar {
            let span = signal.span();
            let module = Ident::new("signal", span);
            self.checks.borrow_mut().extend(quote_spanned! {span=>
                const _: () = ::locksley::macro_private::check_signal(&#module::#signal, #text);
                let _ = #module::#signal;
            });
        }
        build.push_str(" ");
        self.name(&name.to_string(), build);
        build.push_str("=\"");
        build.push_escaped(&text);
        build.push_str("\"");
    }

    /// `::locksley::macro_private::helper(&mut output, &(expr));`, spanned at `span`, so
    /// a value whose type lacks the trait is reported at the expression.
    fn helper_call(&self, helper: &str, expr: &Expr, span: Span) -> TokenStream {
        let output_ident = &self.output_ident;
        let helper = Ident::new(helper, span);
        quote_spanned! {span=>
            ::locksley::macro_private::#helper(&mut #output_ident, &(#expr));
        }
    }

    /// As [`Self::helper_call`] for `url_value`, which also takes a reference to a route.
    fn url_value(&self, expr: &Expr, span: Span) -> TokenStream {
        let output_ident = &self.output_ident;
        let import = quote!(
            use ::locksley::macro_private::UrlOrWritten as _;
        );
        quote_spanned! {span=>
            {
                #import
                ::locksley::macro_private::url_value(
                    &mut #output_ident,
                    ::locksley::macro_private::look_through(&(#expr)).url_or_written(),
                );
            }
        }
    }

    /// For a checked name, emits
    /// `const _: () = ::locksley::macro_private::check_class(class::NAME, "name");`
    /// (or `check_id(id::NAME, ..)`), spanned at the name's first token: the path
    /// resolves where the template is written, a misspelling is rustc's error at the
    /// name, and the reference counts as a use of the constant. Rustc 1.88, the MSRV, does
    /// not count one in a `const _` item: for it, `let _ = class::NAME;` follows each check.
    fn check_name(&self, name: &HtmlName, checked: Checked) {
        let NameKind::Checked(text) = names::classify(name) else {
            return;
        };
        let Some(constant) = names::const_name(&text) else {
            return;
        };
        let span = names::first_span(name);
        let constant = Ident::new(&constant, span);
        let (module, function) = match checked {
            Checked::Class => (Ident::new("class", span), Ident::new("check_class", span)),
            Checked::Id => (Ident::new("id", span), Ident::new("check_id", span)),
        };
        self.checks.borrow_mut().extend(quote_spanned! {span=>
            const _: () = ::locksley::macro_private::#function(#module::#constant, #text);
            let _ = #module::#constant;
        });
    }

    fn builder(&self) -> Builder {
        Builder::new(self.output_ident.clone())
    }

    fn markups<E: Into<Element>>(&self, markups: Markups<E>, build: &mut Builder) {
        for markup in markups.markups {
            self.markup(markup, build);
        }
    }

    fn markup<E: Into<Element>>(&self, markup: Markup<E>, build: &mut Builder) {
        match markup {
            Markup::Block(block) => {
                if block.markups.markups.iter().any(|markup| {
                    matches!(
                        *markup,
                        Markup::ControlFlow(ControlFlow {
                            kind: ControlFlowKind::Let(_),
                            ..
                        })
                    )
                }) {
                    self.block(block, build);
                } else {
                    self.markups(block.markups, build);
                }
            }
            Markup::Lit(lit) => match self.context.get() {
                TextContext {
                    raw_text: Some(_),
                    foreign: false,
                } => build.push_raw_text(&lit.value()),
                _ => build.push_escaped(&lit.value()),
            },
            Markup::Splice { expr, .. } if self.in_attr_value.get() => {
                let expr = expr.node;
                let span = expr.span();
                build.push_tokens(self.helper_call("attr_text", &expr, span));
            }
            Markup::Splice { expr, .. } => match self.context.get().raw_text {
                Some(element) => build.push_tokens(self.raw_text(element, &expr.node)),
                None => self.splice(expr.node, build),
            },
            Markup::Element(element) => self.element(element.into(), build),
            Markup::ControlFlow(control_flow) => self.control_flow(control_flow, build),
            Markup::Semi(_) | Markup::Error(_) => {}
            // Maud consumes the keyword, reports it and goes on with what follows.
            Markup::StrayKeyword { markup, .. } => self.markup(*markup, build),
        }
    }

    fn block<E: Into<Element>>(&self, block: Block<E>, build: &mut Builder) {
        let markups = {
            let mut build = self.builder();
            self.markups(block.markups, &mut build);
            build.finish()
        };

        build.push_tokens(quote!({ #markups }));
    }

    fn splice(&self, expr: impl ToTokens, build: &mut Builder) {
        let output_ident = &self.output_ident;
        build.push_tokens(
            quote!(::locksley::macro_private::render_to!(&(#expr), &mut #output_ident);),
        );
    }

    /// A splice directly inside a raw text element, spanned at `expr`, so a plain
    /// string is reported there.
    fn raw_text(&self, element: RawTextElement, expr: &Expr) -> TokenStream {
        let span = expr.span();
        let output_ident = &self.output_ident;
        let foreign = self.context.get().foreign;
        let element = match element {
            RawTextElement::Script => Ident::new("Script", span),
            RawTextElement::Style => Ident::new("Style", span),
        };
        quote_spanned! {span=>
            ::locksley::macro_private::raw_text::<::locksley::macro_private::#element, _>(
                &mut #output_ident,
                &(#expr),
                #foreign,
            );
        }
    }

    /// An element's `#(expr)`, through `id_value`, whose bound `strict-values` tightens.
    fn id_splice(&self, expr: Expr, build: &mut Builder) {
        let span = expr.span();
        let output_ident = &self.output_ident;
        build.push_tokens(quote_spanned! {span=>
            ::locksley::macro_private::attr_text(
                &mut #output_ident,
                ::locksley::macro_private::id_value(&(#expr))
            );
        });
    }

    fn element(&self, element: Element, build: &mut Builder) {
        let element_name = element
            .name
            .as_ref()
            .map_or_else(|| "div".to_owned(), HtmlName::to_string);
        // Attribute values are HTML text, also on an element nested in a `script`.
        let outer = self.context.take();
        build.push_str("<");
        self.name(&element_name, build);
        self.attrs(element.attrs, build);
        build.push_str(">");
        if let ElementBody::Block(block) = element.body {
            self.context.set(outer.inside(&element_name));
            if outer.drops_leading_newline(&element_name) {
                build.keep_leading_newline(|build| self.markups(block.markups, build));
            } else {
                self.markups(block.markups, build);
            }
            build.push_str("</");
            self.name(&element_name, build);
            build.push_str(">");
        }
        self.context.set(outer);
    }

    fn name(&self, name: &str, build: &mut Builder) {
        build.push_escaped(name);
    }

    fn name_or_markup(&self, name: HtmlNameOrMarkup, checked: Checked, build: &mut Builder) {
        match name {
            HtmlNameOrMarkup::HtmlName(name) => {
                self.check_name(&name, checked);
                self.name(&name.to_string(), build);
            }
            HtmlNameOrMarkup::Markup(markup) => {
                self.in_attr_value(|| self.markup(markup, build));
            }
        }
    }

    /// An element's id: a name (checked against `id::NAME`), a family (a call of
    /// `id::function`), a splice or the block form.
    fn element_id(&self, id: ElementId, build: &mut Builder) {
        match id {
            ElementId::Value(IdRefValue::Name(name)) => self.id_name(&name, build),
            ElementId::Value(IdRefValue::Splice { expr, .. }) => self.id_splice(expr.node, build),
            ElementId::Markup(markup) => {
                // The block form: allowed unless the application enables `strict-values`
                // (the bound on `id_block`, so this crate needs no feature).
                let span = match &markup {
                    Markup::Block(block) => block.brace.token.span.join(),
                    _ => Span::call_site(),
                };
                build.push_tokens(quote_spanned! {span=>
                    ::locksley::macro_private::id_block(());
                });
                self.in_attr_value(|| self.markup(markup, build));
            }
        }
    }

    /// An id name written literally: a fixed id is its text, checked against the
    /// constant; a family is the call of its function, rendered through the `Id`. A family
    /// the check reported generates nothing.
    fn id_name(&self, name: &IdName, build: &mut Builder) {
        match name.plain() {
            Some(plain) => {
                self.check_name(&plain, Checked::Id);
                self.name(&plain.to_string(), build);
            }
            None => {
                if let Some(call) = family::call(name) {
                    self.splice(call, build);
                }
            }
        }
    }

    /// `::locksley::macro_private::id_ref(expr)`, spanned at `span`, so a value that
    /// is not an `Id` is reported at the expression.
    fn id_ref(expr: Expr, span: Span) -> Expr {
        parse_quote_spanned!(span=> ::locksley::macro_private::id_ref(#expr))
    }

    /// `::locksley::macro_private::id_ref_list(&mut output, " name=\"", &(expr))`,
    /// spanned at `span`: writes the attribute with the ids, or nothing for an empty
    /// list. A value that is not a list of ids is reported at the expression.
    fn id_ref_list(&self, name: &str, expr: &Expr, span: Span) -> TokenStream {
        let output_ident = &self.output_ident;
        let mut prefix = String::from(" ");
        escape::escape_to_string(name, &mut prefix);
        prefix.push_str("=\"");
        quote_spanned! {span=>
            ::locksley::macro_private::id_ref_list(&mut #output_ident, #prefix, &(#expr));
        }
    }

    /// The items of an id-reference value (`attr=#x` or `attr=(#a #b)`), in source
    /// order, separated by one space. Names are static text (checked against
    /// `id::NAME`); `#(expr)` renders through `id_ref`.
    fn id_ref_items(&self, name: &str, items: Vec<IdRefItem>, build: &mut Builder) {
        build.push_str(" ");
        self.name(name, build);
        build.push_str("=\"");
        for (index, item) in items.into_iter().enumerate() {
            if index > 0 {
                build.push_str(" ");
            }
            match item.value {
                IdRefValue::Name(id) => self.id_name(&id, build),
                IdRefValue::Splice { expr, .. } => {
                    let expr = expr.node;
                    let span = expr.span();
                    self.splice(Self::id_ref(expr, span), build);
                }
            }
        }
        build.push_str("\"");
    }

    fn attr(&self, name: HtmlName, value: AttributeType, build: &mut Builder) {
        // Id-reference attributes render their values through `id_ref` (one id) or
        // `id_ref_list` (list-valued); a quoted name is not one (the unchecked escape
        // hatch).
        let rule = if names::is_unchecked_attribute(&name) {
            ValueRule::Plain
        } else {
            names::value_rule(&name.to_string())
        };
        let id_ref = matches!(rule, ValueRule::IdRef | ValueRule::IdList);
        let list = rule == ValueRule::IdList;
        match &value {
            AttributeType::Js { js, .. } => {
                self.js_attr(&name, js, build);
                return;
            }
            AttributeType::Signal { name: signal, .. } => {
                self.signal_attr(&name, &signal.token, build);
                return;
            }
            _ => {}
        }
        // Datastar values render through their value helper (feature `datastar`).
        let helper = self.value_helper(&name);
        let name = name.to_string();
        let value = match (helper, value) {
            (
                Some(helper),
                AttributeType::Normal {
                    value: Markup::Splice { expr, .. },
                    ..
                },
            ) => {
                let expr = expr.node;
                let span = expr.span();
                build.push_str(" ");
                self.name(&name, build);
                build.push_str("=\"");
                build.push_tokens(self.helper_call(helper, &expr, span));
                build.push_str("\"");
                return;
            }
            (
                Some(helper),
                AttributeType::Optional {
                    toggler: Toggler { cond, .. },
                    ..
                },
            ) => {
                let cond = cond.node;
                // As for id references: the binding and its use are located at the option.
                let span = Span::call_site().located_at(cond.span());
                let inner_value = Ident::new("inner_value", span);
                let body = {
                    let mut build = self.builder();
                    build.push_str(" ");
                    self.name(&name, &mut build);
                    build.push_str("=\"");
                    build.push_tokens(self.helper_call(helper, &parse_quote!(#inner_value), span));
                    build.push_str("\"");
                    build.finish()
                };
                build.push_tokens(quote!(if let Some(#inner_value) = (#cond) { #body }));
                return;
            }
            (_, value) => value,
        };
        match value {
            AttributeType::Normal {
                value: Markup::Splice { expr, .. },
                ..
            } if list => {
                let expr = expr.node;
                let span = expr.span();
                build.push_tokens(self.id_ref_list(&name, &expr, span));
            }
            AttributeType::Normal {
                value: Markup::Splice { expr, .. },
                ..
            } if id_ref => {
                let expr = expr.node;
                let span = expr.span();
                build.push_str(" ");
                self.name(&name, build);
                build.push_str("=\"");
                self.splice(Self::id_ref(expr, span), build);
                build.push_str("\"");
            }
            AttributeType::Normal {
                value: Markup::Splice { expr, .. },
                ..
            } if rule == ValueRule::Url => {
                let expr = expr.node;
                let span = expr.span();
                build.push_str(" ");
                self.name(&name, build);
                build.push_str("=\"");
                build.push_tokens(self.url_value(&expr, span));
                build.push_str("\"");
            }
            AttributeType::Normal { value, .. }
                if rule == ValueRule::Url
                    && matches!(value, Markup::Block(_))
                    && url::literal_text(&value).is_some() =>
            {
                build.push_str(" ");
                self.name(&name, build);
                build.push_str("=\"");
                build.push_escaped(&url::literal_text(&value).unwrap_or_default());
                build.push_str("\"");
            }
            AttributeType::Normal {
                value: value @ (Markup::Block(_) | Markup::ControlFlow(_) | Markup::Element(_)),
                ..
            } if rule == ValueRule::Url => {
                let span = match &value {
                    Markup::Block(block) => block.brace.token.span.join(),
                    _ => Span::call_site(),
                };
                let output_ident = &self.output_ident;
                let start = Ident::new("__locksley_url_start", Span::mixed_site());
                build.push_str(" ");
                self.name(&name, build);
                build.push_str("=\"");
                build.push_tokens(quote_spanned! {span=>
                    ::locksley::macro_private::url_block(());
                    let #start = ::locksley::macro_private::url_start(&#output_ident);
                });
                self.in_attr_value(|| self.markup(value, build));
                build.push_tokens(quote!(
                    ::locksley::macro_private::url_end(&mut #output_ident, #start);
                ));
                build.push_str("\"");
            }
            AttributeType::Normal {
                value: Markup::Lit(lit),
                ..
            } if rule == ValueRule::Srcdoc => {
                let mut body = String::new();
                escape::escape_to_string(&lit.value(), &mut body);
                build.push_str(" ");
                self.name(&name, build);
                build.push_str("=\"");
                build.push_escaped(&body);
                build.push_str("\"");
            }
            AttributeType::Normal { value, .. } if rule == ValueRule::Srcdoc => {
                build.push_str(" ");
                self.name(&name, build);
                build.push_str("=\"");
                self.srcdoc_body(|build| self.markup(value, build), build);
                build.push_str("\"");
            }
            AttributeType::Normal { value, .. } => {
                build.push_str(" ");
                self.name(&name, build);
                build.push_str("=\"");
                self.in_attr_value(|| self.markup(value, build));
                build.push_str("\"");
            }
            AttributeType::IdRef { item, .. } => {
                self.id_ref_items(&name, vec![item], build);
            }
            AttributeType::IdRefList { items, .. } => {
                // The parentheses are not rendered.
                self.id_ref_items(&name, items, build);
            }
            AttributeType::Optional {
                toggler: Toggler { cond, .. },
                ..
            } if list => {
                let cond = cond.node;
                // As for single ids below: the binding and its use are located at the
                // option, with call-site hygiene on both sides.
                let span = Span::call_site().located_at(cond.span());
                let inner_value = Ident::new("inner_value", span);
                let body = self.id_ref_list(&name, &parse_quote!(#inner_value), span);
                build.push_tokens(quote!(if let Some(#inner_value) = (#cond) { #body }));
            }
            AttributeType::Optional {
                toggler: Toggler { cond, .. },
                ..
            } => {
                let cond = cond.node;
                // For an id reference, the binding and its use are located at the option
                // (with call-site hygiene on both sides, so it also works when the option
                // comes from a `macro_rules!` fragment), so a value that is not an `Id` is
                // reported there rather than at the whole template.
                let span = Span::call_site().located_at(cond.span());
                let inner_value = Ident::new("inner_value", span);
                let body = {
                    let mut build = self.builder();
                    build.push_str(" ");
                    self.name(&name, &mut build);
                    build.push_str("=\"");
                    if id_ref {
                        self.splice(Self::id_ref(parse_quote!(#inner_value), span), &mut build);
                    } else if rule == ValueRule::Url {
                        build.push_tokens(self.url_value(&parse_quote!(#inner_value), span));
                    } else if rule == ValueRule::Srcdoc {
                        self.srcdoc_body(|build| self.splice(&inner_value, build), &mut build);
                    } else {
                        build.push_tokens(self.helper_call(
                            "attr_text",
                            &parse_quote!(#inner_value),
                            span,
                        ));
                    }
                    build.push_str("\"");
                    build.finish()
                };
                build.push_tokens(quote!(if let Some(#inner_value) = (#cond) { #body }));
            }
            // Handled above.
            AttributeType::Js { .. } | AttributeType::Signal { .. } => {}
            AttributeType::Empty(None) => {
                build.push_str(" ");
                self.name(&name, build);
            }
            AttributeType::Empty(Some(Toggler { cond, .. })) => {
                let cond = cond.node;
                let body = {
                    let mut build = self.builder();
                    build.push_str(" ");
                    self.name(&name, &mut build);
                    build.finish()
                };
                build.push_tokens(quote!(if (#cond) { #body }));
            }
        }
    }

    /// The value of `srcdoc`: written as an element body, then escaped once more.
    fn srcdoc_body(&self, body: impl FnOnce(&mut Builder), build: &mut Builder) {
        let output_ident = &self.output_ident;
        let start = Ident::new("__locksley_srcdoc_start", Span::mixed_site());
        build.push_tokens(quote!(
            let #start = ::locksley::macro_private::url_start(&#output_ident);
        ));
        body(build);
        build.push_tokens(quote!(
            ::locksley::macro_private::srcdoc_end(&mut #output_ident, #start);
        ));
    }

    /// Classes, the id, then the named attributes (keep in sync with `cli/src/migrate/order.rs`).
    fn attrs(&self, attrs: Vec<Attribute>, build: &mut Builder) {
        let (classes, id, named_attrs) = split_attrs(attrs);

        if !classes.is_empty() {
            // Static classes first, then toggled ones (Maud's order), separated by single
            // spaces. Toggled classes after a static class always take a space; without a
            // static class a runtime flag tracks whether one was written yet, so the value
            // never starts with a space (Maud rendered `p.a[on].x` as `class=" xa"`).
            let (statics, toggled): (Vec<_>, Vec<_>) = classes
                .into_iter()
                .partition(|(_, toggler)| toggler.is_none());
            let any_static = !statics.is_empty();

            build.push_str(" ");
            self.name("class", build);
            build.push_str("=\"");
            for (i, (name, _)) in statics.into_iter().enumerate() {
                if i > 0 {
                    build.push_str(" ");
                }
                self.name_or_markup(name, Checked::Class, build);
            }

            let sep = Ident::new("__locksley_class_sep", Span::mixed_site());
            let count = toggled.len();
            if !any_static && count > 1 {
                build.push_tokens(quote!(let mut #sep = false;));
            }
            for (j, (name, toggler)) in toggled.into_iter().enumerate() {
                let Some(toggler) = toggler else { continue };
                let output_ident = &self.output_ident;
                let body = {
                    let mut build = self.builder();
                    if any_static {
                        build.push_str(" ");
                    } else if j > 0 {
                        build.push_tokens(quote!(
                            if #sep { #output_ident.push_already_escaped(" "); }
                        ));
                    }
                    self.name_or_markup(name, Checked::Class, &mut build);
                    if !any_static && count > 1 && j + 1 < count {
                        build.push_tokens(quote!(#sep = true;));
                    }
                    build.finish()
                };
                build.push_tokens(quote!(if (#toggler) { #body }));
            }

            build.push_str("\"");
        }

        if let Some(id) = id {
            build.push_str(" ");
            self.name("id", build);
            build.push_str("=\"");
            self.element_id(id, build);
            build.push_str("\"");
        }

        for (name, attr_type) in named_attrs {
            self.attr(name, attr_type, build);
        }
    }

    fn control_flow<E: Into<Element>>(&self, control_flow: ControlFlow<E>, build: &mut Builder) {
        match control_flow.kind {
            ControlFlowKind::If(if_) => self.control_flow_if(if_, build),
            ControlFlowKind::Let(let_) => self.control_flow_let(let_.node, build),
            ControlFlowKind::For(for_) => self.control_flow_for(for_, build),
            ControlFlowKind::While(while_) => self.control_flow_while(while_, build),
            ControlFlowKind::Match(match_) => self.control_flow_match(match_, build),
        }
    }

    fn control_flow_if<E: Into<Element>>(
        &self,
        IfExpr {
            if_token,
            cond,
            then_branch,
            else_branch,
        }: IfExpr<E>,
        build: &mut Builder,
    ) {
        let if_token = if_token.token;
        let cond = cond.node;
        build.push_tokens(quote!(#if_token #cond));
        self.block(then_branch, build);

        if let Some((_, else_token, if_or_block)) = else_branch {
            let else_token = else_token.token;
            build.push_tokens(quote!(#else_token));
            self.control_flow_if_or_block(*if_or_block, build);
        }
    }

    fn control_flow_if_or_block<E: Into<Element>>(
        &self,
        if_or_block: IfOrBlock<E>,
        build: &mut Builder,
    ) {
        match if_or_block {
            IfOrBlock::If(if_) => self.control_flow_if(if_, build),
            IfOrBlock::Block(block) => self.block(block, build),
        }
    }

    fn control_flow_let(&self, let_: Local, build: &mut Builder) {
        build.push_tokens(let_.to_token_stream());
    }

    fn control_flow_for<E: Into<Element>>(
        &self,
        ForExpr {
            for_token,
            pat,
            in_token,
            expr,
            body,
        }: ForExpr<E>,
        build: &mut Builder,
    ) {
        let (for_token, pat, in_token, expr) =
            (for_token.token, pat.node, in_token.token, expr.node);
        build.push_tokens(quote!(#for_token #pat #in_token (#expr)));
        self.block(body, build);
    }

    fn control_flow_while<E: Into<Element>>(
        &self,
        WhileExpr {
            while_token,
            cond,
            body,
        }: WhileExpr<E>,
        build: &mut Builder,
    ) {
        let (while_token, cond) = (while_token.token, cond.node);
        build.push_tokens(quote!(#while_token #cond));
        self.block(body, build);
    }

    fn control_flow_match<E: Into<Element>>(
        &self,
        MatchExpr {
            match_token,
            expr,
            brace,
            arms,
        }: MatchExpr<E>,
        build: &mut Builder,
    ) {
        let arms = {
            let mut build = self.builder();
            for MatchArm {
                pat,
                guard,
                fat_arrow,
                body,
                comma,
            } in arms
            {
                let pat = pat.node;
                build.push_tokens(quote!(#pat));
                if let Some((if_token, cond)) = guard {
                    let (if_token, cond) = (if_token.token, cond.node);
                    build.push_tokens(quote!(#if_token #cond));
                }
                let fat_arrow = fat_arrow.token;
                build.push_tokens(quote!(#fat_arrow));
                self.block(
                    Block {
                        brace: Delim::new(Brace::default()),
                        markups: Markups {
                            markups: vec![body],
                        },
                    },
                    &mut build,
                );
                let comma = comma.map(|comma| comma.token);
                build.push_tokens(quote!(#comma));
            }
            build.finish()
        };

        let mut arm_block = TokenStream::new();

        brace.token.surround(&mut arm_block, |tokens| {
            arms.to_tokens(tokens);
        });

        let (match_token, expr) = (match_token.token, expr.node);
        build.push_tokens(quote!(#match_token #expr #arm_block));
    }
}

////////////////////////////////////////////////////////

#[expect(
    clippy::type_complexity,
    reason = "a one-off tuple of the three attribute groups"
)]
fn split_attrs(
    attrs: Vec<Attribute>,
) -> (
    Vec<(HtmlNameOrMarkup, Option<Expr>)>,
    Option<ElementId>,
    Vec<(HtmlName, AttributeType)>,
) {
    let mut classes = vec![];
    let mut id = None;
    let mut named_attrs = vec![];

    for attr in attrs {
        match attr {
            Attribute::Class { name, toggler, .. } => {
                classes.push((name, toggler.map(|toggler| toggler.cond.node)));
            }
            Attribute::Id { id: element_id, .. } => id = Some(element_id),
            Attribute::Named {
                name, attr_type, ..
            } => named_attrs.push((name, attr_type)),
        }
    }

    (classes, id, named_attrs)
}

////////////////////////////////////////////////////////

struct Builder {
    output_ident: Ident,
    tokens: TokenStream,
    tail: String,
    at_body_start: bool,
    measured_bodies: Vec<Ident>,
}

impl Builder {
    fn new(output_ident: Ident) -> Builder {
        Builder {
            output_ident,
            tokens: TokenStream::new(),
            tail: String::new(),
            at_body_start: false,
            measured_bodies: Vec::new(),
        }
    }

    /// Writes `body` with a newline in front if it starts with a line break.
    // No block around the body: a `@let` in it stays in scope after the element. So the
    // variables of nested bodies need different names.
    fn keep_leading_newline(&mut self, body: impl FnOnce(&mut Builder)) {
        let open = self.measured_bodies.len();
        self.at_body_start = true;
        body(self);
        self.at_body_start = false;
        if self.measured_bodies.len() > open
            && let Some(start) = self.measured_bodies.pop()
        {
            let output_ident = self.output_ident.clone();
            self.push_tokens(quote!(
                ::locksley::macro_private::keep_leading_newline(&mut #output_ident, #start);
            ));
        }
    }

    // KEEP IN SYNC with `keep_leading_newline` in `locksley/src/lib.rs`, the copy for
    // rendered values. Escaping does not change whether a text starts with a line break.
    fn before_text(&mut self, string: &str) {
        if !string.is_empty()
            && std::mem::take(&mut self.at_body_start)
            && string.starts_with(['\n', '\r'])
        {
            self.tail.push('\n');
        }
    }

    fn push_str(&mut self, string: &'static str) {
        self.before_text(string);
        self.tail.push_str(string);
    }

    fn push_escaped(&mut self, string: &str) {
        self.before_text(string);
        escape::escape_to_string(string, &mut self.tail);
    }

    /// A literal of a `script` or `style`; the check rejects one that ends the element.
    fn push_raw_text(&mut self, string: &str) {
        self.tail.push_str(string);
    }

    fn push_tokens(&mut self, tokens: TokenStream) {
        self.cut();
        if std::mem::take(&mut self.at_body_start) {
            let start = Ident::new(
                &format!("__locksley_body_start_{}", self.measured_bodies.len()),
                Span::mixed_site(),
            );
            let output_ident = &self.output_ident;
            self.tokens.extend(quote!(
                let #start = ::locksley::macro_private::url_start(&#output_ident);
            ));
            self.measured_bodies.push(start);
        }
        self.tokens.extend(tokens);
    }

    fn cut(&mut self) {
        if self.tail.is_empty() {
            return;
        }
        let push_str_expr = {
            let output_ident = self.output_ident.clone();
            let tail = &self.tail;
            quote!(#output_ident.push_already_escaped(#tail);)
        };
        self.tail.clear();
        self.tokens.extend(push_str_expr);
    }

    fn finish(mut self) -> TokenStream {
        self.cut();
        self.tokens
    }

    fn finish_maybe_string_literal(self) -> Result<String, TokenStream> {
        if self.tokens.is_empty() {
            return Ok(self.tail);
        }
        Err(self.finish())
    }
}
