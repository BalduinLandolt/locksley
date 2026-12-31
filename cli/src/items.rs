//! What the Rust code around the macros says: names in scope, where statements start, the
//! declared signals, and the lint `local_signal_deserialized`.

use std::{collections::HashMap, ops::Range};

use locksley_syntax::lint::{Finding, Scope};
use proc_macro2::{Span, TokenTree};
use quote::ToTokens;
use serde::Serialize;
use syn::{
    Attribute, Block, ExprClosure, ExprForLoop, ExprIf, ExprLet, ExprWhile, Field, File,
    GenericArgument, ImplItem, ImplItemFn, Item, ItemFn, ItemStruct, Local, Macro, Meta, Path,
    PathArguments, Signature, Stmt, Token, TraitItem, TraitItemFn, Type,
    ext::IdentExt,
    punctuated::Punctuated,
    spanned::Spanned,
    visit::{self, Visit},
};

/// What is known about the Rust code of a file. The default knows nothing.
#[derive(Default)]
pub(crate) struct Items {
    /// The macro calls, by the offset of their opening delimiter.
    calls: HashMap<usize, Call>,
    pub(crate) signals: Vec<SignalField>,
    pub(crate) findings: Vec<Finding>,
    /// The range inside the braces of each function, a nested one after the one around it.
    pub(crate) functions: Vec<Range<usize>>,
}

/// A field of a struct that derives `Signals`, not of a patch.
pub(crate) struct SignalField {
    pub(crate) name: String,
    pub(crate) at: usize,
    pub(crate) owner: String,
    pub(crate) ty: String,
    pub(crate) kind: SignalKind,
    /// Whether only the server reads it: `#[signals(server)]`.
    pub(crate) server: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) enum SignalKind {
    Bool,
    Num,
    Str,
    /// An alias, or a type that is no signal.
    #[serde(rename = "unknown")]
    Unknown,
}

impl SignalKind {
    /// Keep in sync with the implementations of `SignalType` in `locksley/src/js.rs`
    /// (`cli/tests/list.rs` compares them).
    fn of(ty: &Type) -> Self {
        match ty {
            Type::Reference(reference) if is_named(&reference.elem, "str") => Self::Str,
            Type::Paren(paren) => Self::of(&paren.elem),
            Type::Path(path) => match path.path.segments.last() {
                Some(last) => match last.ident.to_string().as_str() {
                    "bool" => Self::Bool,
                    "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "f64" => Self::Num,
                    "String" => Self::Str,
                    "Cow" if borrows_str(&last.arguments) => Self::Str,
                    _ => Self::Unknown,
                },
                None => Self::Unknown,
            },
            _ => Self::Unknown,
        }
    }
}

fn borrows_str(arguments: &PathArguments) -> bool {
    match arguments {
        PathArguments::AngleBracketed(arguments) => arguments
            .args
            .iter()
            .any(|argument| matches!(argument, GenericArgument::Type(ty) if is_named(ty, "str"))),
        _ => false,
    }
}

#[derive(Default)]
struct Call {
    scope: Scope,
    /// Of a `js!`: where the call starts, and [`starts`] of the innermost statement or item.
    anchors: Vec<usize>,
}

impl Items {
    pub(crate) fn read(file: &File) -> Self {
        let mut reader = Reader {
            items: Self::default(),
            scope: Scope::default(),
            statement: None,
        };
        reader.visit_file(file);
        reader.items
    }

    /// The names in scope at the macro call that opens at `open`.
    pub(crate) fn scope(&self, open: usize) -> Scope {
        self.calls
            .get(&open)
            .map(|call| call.scope.clone())
            .unwrap_or_default()
    }

    /// Where a suppression comment covers the whole macro call that opens at `open`.
    pub(crate) fn anchors(&self, open: usize) -> &[usize] {
        self.calls.get(&open).map_or(&[], |call| &call.anchors)
    }
}

struct Reader<'ast> {
    items: Items,
    scope: Scope,
    /// The innermost statement or item.
    statement: Option<&'ast dyn ToTokens>,
}

/// Where a comment above `node` can stand: before each of its attributes and doc comments,
/// and before the code after them.
fn starts(node: &dyn ToTokens) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut tokens = node.to_token_stream().into_iter();
    while let Some(token) = tokens.next() {
        starts.push(token.span().byte_range().start);
        if !matches!(&token, TokenTree::Punct(punct) if punct.as_char() == '#') {
            break;
        }
        // The attribute's brackets.
        tokens.next();
    }
    starts
}

impl<'ast> Reader<'ast> {
    fn scoped(&mut self, inner: impl FnOnce(&mut Self)) {
        let mark = self.scope.enter();
        inner(self);
        self.scope.leave(mark);
    }

    /// Runs `inner` with `node` as the innermost statement or item.
    fn within(&mut self, node: &'ast dyn ToTokens, inner: impl FnOnce(&mut Self)) {
        let outer = self.statement.replace(node);
        inner(self);
        self.statement = outer;
    }

    fn function(&mut self, signature: &'ast Signature, body: &'ast Block) {
        let braces = body.brace_token.span;
        let inside = braces.open().byte_range().end..braces.close().byte_range().start;
        self.items.functions.push(inside);
        let outer = std::mem::replace(&mut self.scope, Scope::of_function(signature));
        self.visit_block(body);
        self.scope = outer;
    }
}

impl<'ast> Visit<'ast> for Reader<'ast> {
    fn visit_item(&mut self, item: &'ast Item) {
        // An item in a function does not see the function's names.
        let outer = std::mem::take(&mut self.scope);
        self.within(item, |reader| visit::visit_item(reader, item));
        self.scope = outer;
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        self.within(item, |reader| visit::visit_impl_item(reader, item));
    }

    fn visit_trait_item(&mut self, item: &'ast TraitItem) {
        self.within(item, |reader| visit::visit_trait_item(reader, item));
    }

    fn visit_item_fn(&mut self, item: &'ast ItemFn) {
        self.function(&item.sig, &item.block);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast ImplItemFn) {
        self.function(&item.sig, &item.block);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast TraitItemFn) {
        if let Some(body) = &item.default {
            self.function(&item.sig, body);
        }
    }

    fn visit_item_struct(&mut self, item: &'ast ItemStruct) {
        self.local_signals(item);
        self.declared_signals(item);
    }

    fn visit_block(&mut self, block: &'ast Block) {
        self.scoped(|reader| visit::visit_block(reader, block));
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        self.within(stmt, |reader| visit::visit_stmt(reader, stmt));
    }

    fn visit_local(&mut self, local: &'ast Local) {
        visit::visit_local(self, local);
        self.scope.bind_local(local);
    }

    /// A `let` in a condition or a guard: the rest of the condition sees its names. The
    /// caller holds the scope.
    fn visit_expr_let(&mut self, expr: &'ast ExprLet) {
        self.visit_expr(&expr.expr);
        self.scope.bind(&expr.pat);
    }

    fn visit_expr_if(&mut self, expr: &'ast ExprIf) {
        self.scoped(|reader| {
            reader.visit_expr(&expr.cond);
            reader.visit_block(&expr.then_branch);
        });
        if let Some((_, otherwise)) = &expr.else_branch {
            self.visit_expr(otherwise);
        }
    }

    fn visit_expr_while(&mut self, expr: &'ast ExprWhile) {
        self.scoped(|reader| {
            reader.visit_expr(&expr.cond);
            reader.visit_block(&expr.body);
        });
    }

    fn visit_expr_for_loop(&mut self, expr: &'ast ExprForLoop) {
        self.visit_expr(&expr.expr);
        self.scoped(|reader| {
            reader.scope.bind_loop(&expr.pat, &expr.expr);
            reader.visit_block(&expr.body);
        });
    }

    fn visit_expr_closure(&mut self, expr: &'ast ExprClosure) {
        self.scoped(|reader| {
            for input in &expr.inputs {
                reader.scope.bind(input);
            }
            reader.visit_expr(&expr.body);
        });
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        self.scoped(|reader| {
            reader.scope.bind(&arm.pat);
            reader.visit_pat(&arm.pat);
            reader.visit_expr(&arm.body);
        });
    }

    fn visit_macro(&mut self, mac: &'ast Macro) {
        let open: Span = mac.delimiter.span().open();
        let is_js = mac
            .path
            .segments
            .last()
            .is_some_and(|last| last.ident == "js");
        let anchors = if is_js {
            let statement = self.statement.map(starts).unwrap_or_default();
            starts(mac).into_iter().chain(statement).collect()
        } else {
            Vec::new()
        };
        self.items.calls.insert(
            open.byte_range().start,
            Call {
                scope: self.scope.clone(),
                anchors,
            },
        );
    }
}

impl Reader<'_> {
    fn declared_signals(&mut self, item: &ItemStruct) {
        if !derives(&item.attrs, "Signals") || has_signals_option(&item.attrs, "patch") {
            return;
        }
        for field in &item.fields {
            let Some(name) = &field.ident else {
                continue;
            };
            let ty = field.ty.span().source_text();
            self.items.signals.push(SignalField {
                name: name.unraw().to_string(),
                at: name.span().byte_range().start,
                owner: item.ident.to_string(),
                ty: ty.unwrap_or_else(|| field.ty.to_token_stream().to_string()),
                kind: SignalKind::of(&field.ty),
                server: has_signals_option(&field.attrs, "server"),
            });
        }
    }

    /// `local_signal_deserialized`.
    fn local_signals(&mut self, item: &ItemStruct) {
        if !derives(&item.attrs, "Signals")
            || !derives(&item.attrs, "Deserialize")
            || needs_no_value(&item.attrs)
        {
            return;
        }
        for field in &item.fields {
            let Some(name) = &field.ident else {
                continue;
            };
            if !name.to_string().starts_with('_')
                || needs_no_value(&field.attrs)
                || is_option(&field.ty)
            {
                continue;
            }
            let anchors = [starts(item), starts(field)].concat();
            self.items.findings.push(
                Finding::new(
                    "local_signal_deserialized",
                    name.span().byte_range().start..end(field),
                    format!(
                        "`{}` expects the local signal `{name}`, which Datastar never sends",
                        item.ident
                    ),
                )
                .help("write `#[serde(skip_deserializing)]` on the field")
                .anchors(anchors),
            );
        }
    }
}

fn end(field: &Field) -> usize {
    field.ty.span().byte_range().end
}

/// Whether the last segment of `ty` is `Option`, for which serde reads a missing value as
/// `None`.
fn is_option(ty: &Type) -> bool {
    is_named(ty, "Option")
}

/// Whether the last segment of `ty` is `name`.
fn is_named(ty: &Type, name: &str) -> bool {
    matches!(ty, Type::Path(path)
        if path.path.segments.last().is_some_and(|last| last.ident == name))
}

/// Whether `attrs` derive the trait `name`, whatever its path.
fn derives(attrs: &[Attribute], name: &str) -> bool {
    metas(attrs)
        .iter()
        .filter(|meta| meta.path().is_ident("derive"))
        .flat_map(paths)
        .any(|path| path.segments.last().is_some_and(|last| last.ident == name))
}

/// Whether `attrs` have `#[signals(option)]`. Keep the options in sync with the derive
/// (`macros/src/signals.rs`).
fn has_signals_option(attrs: &[Attribute], option: &str) -> bool {
    metas(attrs)
        .iter()
        .filter(|meta| meta.path().is_ident("signals"))
        .flat_map(arguments)
        .any(|argument| argument.path().is_ident(option))
}

/// Whether serde gets by without the value: the field is skipped or has a default, or the
/// struct is read as another type.
fn needs_no_value(attrs: &[Attribute]) -> bool {
    metas(attrs)
        .iter()
        .filter(|meta| meta.path().is_ident("serde"))
        .flat_map(arguments)
        .any(|argument| {
            ["skip", "skip_deserializing", "default", "from", "try_from"]
                .iter()
                .any(|name| argument.path().is_ident(name))
        })
}

/// The attributes, those in `cfg_attr` included.
fn metas(attrs: &[Attribute]) -> Vec<Meta> {
    let mut pending: Vec<Meta> = attrs.iter().map(|attr| attr.meta.clone()).collect();
    let mut found = Vec::new();
    while let Some(meta) = pending.pop() {
        if meta.path().is_ident("cfg_attr") {
            pending.extend(arguments(&meta).into_iter().skip(1));
        } else {
            found.push(meta);
        }
    }
    found
}

/// The arguments of `name(a, b = c)`; none when they are something else.
fn arguments(meta: &Meta) -> Vec<Meta> {
    match meta {
        Meta::List(list) => list
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .map(|arguments| arguments.into_iter().collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The paths in `derive(a, b::C)`.
fn paths(meta: &Meta) -> Vec<Path> {
    match meta {
        Meta::List(list) => list
            .parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated)
            .map(|paths| paths.into_iter().collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}
