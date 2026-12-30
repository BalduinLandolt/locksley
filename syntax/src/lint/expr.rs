//! What a Rust expression in a template is, as far as its syntax says.

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use syn::{BinOp, Block, Expr, ExprCall, ExprPath, Lit, LitStr, Macro, Path, Stmt, Type, UnOp};

use super::scope::{Binding, Scope};
use crate::names;
use crate::url::has_allowed_scheme;

/// The expression without parentheses and references around it.
pub(super) fn strip(mut expr: &Expr) -> &Expr {
    loop {
        expr = match expr {
            Expr::Paren(paren) => &paren.expr,
            Expr::Group(group) => &group.expr,
            Expr::Reference(reference) => &reference.expr,
            _ => return expr,
        };
    }
}

/// The expressions one of which is the value of `expr`, each with the scope it stands in:
/// the ends of the branches of an `if` with `else` and of a `match`, else `expr` itself.
/// Branches that return or panic are left out.
pub(super) fn outcomes<'a>(expr: &'a Expr, scope: &Scope) -> Vec<(&'a Expr, Scope)> {
    let mut found = Vec::new();
    collect_outcomes(expr, scope, &mut found);
    found
}

fn collect_outcomes<'a>(expr: &'a Expr, scope: &Scope, found: &mut Vec<(&'a Expr, Scope)>) {
    let stripped = strip(expr);
    match stripped {
        Expr::If(if_expr) => match &if_expr.else_branch {
            Some((_, otherwise)) => {
                let mut then = scope.clone();
                then.bind_condition(&if_expr.cond);
                collect_block(&if_expr.then_branch, stripped, &then, found);
                collect_outcomes(otherwise, scope, found);
            }
            None => found.push((stripped, scope.clone())),
        },
        Expr::Match(match_expr) => {
            for arm in &match_expr.arms {
                let mut inside = scope.clone();
                inside.bind(&arm.pat);
                collect_outcomes(&arm.body, &inside, found);
            }
        }
        Expr::Block(block) if block.label.is_none() => {
            collect_block(&block.block, stripped, scope, found);
        }
        Expr::Return(_) | Expr::Break(_) | Expr::Continue(_) => {}
        Expr::Macro(mac)
            if ["panic", "unreachable", "todo", "unimplemented"]
                .iter()
                .any(|name| is_macro(&mac.mac, name)) => {}
        _ => found.push((stripped, scope.clone())),
    }
}

/// The value of a block that is one expression; `whole` stands for any other block.
fn collect_block<'a>(
    block: &'a Block,
    whole: &'a Expr,
    scope: &Scope,
    found: &mut Vec<(&'a Expr, Scope)>,
) {
    match block.stmts.as_slice() {
        [Stmt::Expr(expr, None)] => collect_outcomes(expr, scope, found),
        _ => found.push((whole, scope.clone())),
    }
}

/// If `expr` is `module::NAME` (`class::X`) whose `NAME` is the constant of a checked name,
/// returns the path and the name. A longer path (`crate::admin::id::X`) can name another
/// module than the one in scope, whose constants have no literal form.
pub(super) fn constant_path(expr: &Expr, module: &str) -> Option<(String, String)> {
    let Expr::Path(ExprPath {
        qself: None, path, ..
    }) = expr
    else {
        return None;
    };
    let last = in_module(path, module)?;
    let name = names::name_of_const(&last)?;
    Some((format!("{module}::{last}"), name))
}

/// The `NAME` of the path `module::NAME`.
pub(super) fn in_module(path: &Path, module: &str) -> Option<String> {
    let segments: Vec<_> = path.segments.iter().collect();
    let [parent, last] = segments.as_slice() else {
        return None;
    };
    let plain = path.leading_colon.is_none()
        && parent.ident == module
        && parent.arguments.is_none()
        && last.arguments.is_none();
    plain.then(|| last.ident.to_string())
}

/// Whether `mac` calls the macro `name`, with any path.
pub(super) fn is_macro(mac: &Macro, name: &str) -> bool {
    mac.path
        .segments
        .last()
        .is_some_and(|segment| segment.ident == name)
}

/// The last segments of a called path: `Id::new` of `locksley::Id::new(x)`, as
/// `(Some("Id"), "new")`.
pub(super) fn called(call: &ExprCall) -> Option<(Option<String>, String)> {
    let Expr::Path(ExprPath { path, .. }) = &*call.func else {
        return None;
    };
    let mut segments = path.segments.iter().rev();
    let last = segments.next()?.ident.to_string();
    Some((
        segments.next().map(|segment| segment.ident.to_string()),
        last,
    ))
}

pub(super) fn ident(expr: &Expr) -> Option<String> {
    match strip(expr) {
        Expr::Path(ExprPath {
            qself: None, path, ..
        }) => path.get_ident().map(ToString::to_string),
        _ => None,
    }
}

pub(super) fn string_literal(expr: &Expr) -> Option<String> {
    match strip(expr) {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Str(lit) => Some(lit.value()),
            _ => None,
        },
        _ => None,
    }
}

/// The literal in `Id::new("literal")`.
pub(super) fn constant_id(expr: &Expr) -> Option<String> {
    let Expr::Call(call) = strip(expr) else {
        return None;
    };
    match (called(call)?, call.args.len()) {
        ((Some(ty), function), 1) if ty == "Id" && function == "new" => {
            string_literal(call.args.first()?)
        }
        _ => None,
    }
}

/// Methods that give text when their receiver is text.
const STRING_METHODS: &[&str] = &[
    "as_ref",
    "clone",
    "into",
    "to_ascii_lowercase",
    "to_ascii_uppercase",
    "to_lowercase",
    "to_owned",
    "to_uppercase",
    "trim",
];

pub(super) fn binding_of(expr: &Expr, scope: &Scope) -> Binding {
    let expr = strip(expr);
    for module in ["class", "id"] {
        if let Some((path, _)) = constant_path(expr, module) {
            return Binding::Constant(path);
        }
    }
    match expr {
        Expr::Path(ExprPath { path, .. }) => match path.get_ident() {
            Some(name) => scope.get(&name.to_string()).cloned(),
            None => is_infinite(path).then_some(Binding::Float),
        },
        Expr::Lit(lit) => match &lit.lit {
            Lit::Str(lit) => Some(text(&lit.value())),
            _ => None,
        },
        Expr::If(_) | Expr::Match(_) | Expr::Block(_) => {
            let values = outcomes(expr, scope);
            // Without `else`, or with statements, the value is not known.
            let known = !values.iter().any(|(value, _)| std::ptr::eq(*value, expr));
            known.then(|| common(&values))
        }
        Expr::Macro(mac) => ["format", "concat", "stringify"]
            .iter()
            .any(|name| is_macro(&mac.mac, name))
            .then(|| match mac.mac.tokens.clone().into_iter().next() {
                Some(TokenTree::Literal(start)) => {
                    syn::parse_str::<LitStr>(&start.to_string())
                        .map_or(Binding::Str, |start| text(&start.value()))
                }
                _ => Binding::Str,
            }),
        Expr::MethodCall(call) => {
            let method = call.method.to_string();
            let makes_text = matches!(method.as_str(), "to_string" | "as_str");
            if !makes_text && !STRING_METHODS.contains(&method.as_str()) {
                return Binding::Other;
            }
            let receiver = binding_of(&call.receiver, scope);
            if receiver.is_text() {
                Some(receiver)
            } else {
                makes_text.then_some(Binding::Str)
            }
        }
        Expr::Call(call) => matches!(
            called(call),
            Some((Some(ty), function)) if ty == "String" && (function == "from" || function == "new")
        )
        .then(|| {
            call.args
                .first()
                .map(|text| binding_of(text, scope))
                .filter(Binding::is_text)
                .unwrap_or(Binding::Str)
        }),
        Expr::Cast(cast) => Some(binding_of_type(&cast.ty)),
        Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_) | UnOp::Deref(_)) => {
            Some(binding_of(&unary.expr, scope))
        }
        Expr::Binary(binary)
            if matches!(
                binary.op,
                BinOp::Add(_) | BinOp::Sub(_) | BinOp::Mul(_) | BinOp::Div(_) | BinOp::Rem(_)
            ) =>
        {
            let left = binding_of(&binary.left, scope);
            let float = is_float_literal(&binary.left)
                || is_float_literal(&binary.right)
                || left == Binding::Float
                || (!left.is_text() && binding_of(&binary.right, scope) == Binding::Float);
            match left {
                _ if float => Some(Binding::Float),
                left if left.is_text() => Some(left),
                _ => None,
            }
        }
        _ => None,
    }
    .unwrap_or(Binding::Other)
}

/// The binding of text that starts with `start`.
pub(super) fn text(start: &str) -> Binding {
    if start.starts_with(['#', '?']) || has_allowed_scheme(start) {
        Binding::OtherUrl
    } else {
        Binding::Str
    }
}

/// What all `values` are: the same kind of thing, or [`Binding::Other`].
pub(super) fn common(values: &[(&Expr, Scope)]) -> Binding {
    values
        .iter()
        .map(|(value, scope)| binding_of(value, scope))
        .reduce(|first, other| {
            if first.is_text() && other.is_text() && first != other {
                Binding::OtherUrl
            } else if std::mem::discriminant(&first) == std::mem::discriminant(&other) {
                first
            } else {
                Binding::Other
            }
        })
        .unwrap_or(Binding::Other)
}

fn is_float_literal(expr: &Expr) -> bool {
    matches!(strip(expr), Expr::Lit(lit) if matches!(lit.lit, Lit::Float(_)))
}

fn is_infinite(path: &Path) -> bool {
    path.segments.last().is_some_and(|segment| {
        ["INFINITY", "NEG_INFINITY", "NAN"]
            .iter()
            .any(|name| segment.ident == name)
    })
}

pub(super) fn binding_of_type(ty: &Type) -> Binding {
    match ty {
        Type::Reference(reference) => binding_of_type(&reference.elem),
        Type::Paren(paren) => binding_of_type(&paren.elem),
        Type::Path(path) => match path.path.segments.last() {
            Some(last) if last.ident == "str" || last.ident == "String" => Binding::Str,
            Some(last) if last.ident == "f32" || last.ident == "f64" => Binding::Float,
            _ => Binding::Other,
        },
        _ => Binding::Other,
    }
}

/// Iterator adapters that pass their items on as they are.
const SAME_ITEMS: &[&str] = &[
    "by_ref",
    "filter",
    "fuse",
    "inspect",
    "into_iter",
    "peekable",
    "rev",
    "skip",
    "skip_while",
    "step_by",
    "take",
    "take_while",
];

/// Whether an iterator is a method chain that gives the items of `.enumerate()`.
pub(super) fn is_enumerated(mut iterator: &Expr) -> bool {
    loop {
        iterator = match strip(iterator) {
            Expr::MethodCall(call) if call.method == "enumerate" => return true,
            Expr::MethodCall(call) if SAME_ITEMS.iter().any(|name| call.method == name) => {
                &call.receiver
            }
            _ => return false,
        };
    }
}

/// The first loop index in `expr`, also as an argument in a format string (`"row-{i}"`).
/// An expression that binds names of its own (a closure, `match`, `let`) is not looked at.
pub(super) fn loop_index(expr: &impl ToTokens, scope: &Scope) -> Option<String> {
    let tokens = expr.to_token_stream();
    if binds_names(tokens.clone()) {
        return None;
    }
    loop_index_in(tokens, scope)
}

fn binds_names(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Group(group) => binds_names(group.stream()),
        TokenTree::Ident(ident) => ["let", "match", "for"].iter().any(|word| ident == word),
        TokenTree::Punct(punct) => punct.as_char() == '|',
        TokenTree::Literal(_) => false,
    })
}

fn loop_index_in(tokens: TokenStream, scope: &Scope) -> Option<String> {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    let is_index = |name: &str| scope.get(name) == Some(&Binding::LoopIndex);
    let punct = |index: Option<usize>| match index.and_then(|index| trees.get(index)) {
        Some(TokenTree::Punct(punct)) => Some(punct.as_char()),
        _ => None,
    };
    let is_path =
        |index: usize| (punct(Some(index + 1)), punct(Some(index + 2))) == (Some(':'), Some(':'));
    // The names of `Row { i: x }` and `format!(.., i = x)`.
    let is_label = |index: usize| {
        let (next, after) = (punct(Some(index + 1)), punct(Some(index + 2)));
        matches!(next, Some(':' | '=')) && after != next
    };
    // `format!("{i}", i = x)`: the string means that `i`.
    let relabelled = |name: &str| {
        trees.iter().enumerate().any(
            |(index, tree)| matches!(tree, TokenTree::Ident(ident) if ident == name && is_label(index)),
        )
    };
    trees
        .iter()
        .enumerate()
        .find_map(|(index, tree)| match tree {
            // `ids[i]` is an item, which can be a key.
            TokenTree::Group(group)
                if group.delimiter() == Delimiter::Bracket
                    && index.checked_sub(1).is_some_and(|before| {
                        matches!(trees[before], TokenTree::Ident(_) | TokenTree::Group(_))
                    }) =>
            {
                None
            }
            TokenTree::Group(group) => loop_index_in(group.stream(), scope),
            TokenTree::Ident(ident) => {
                let name = ident.to_string();
                // After `.` or `::` it is a field, a method or an item.
                let before = punct(index.checked_sub(1));
                let doubled = before == punct(index.checked_sub(2));
                let part = (before == Some('.') && !doubled) || (before == Some(':') && doubled);
                (!part && !is_label(index) && !is_path(index) && is_index(&name)).then_some(name)
            }
            TokenTree::Literal(literal) => {
                let text = literal.to_string().replace("{{", "");
                text.split('{').skip(1).find_map(|rest| {
                    let name = &rest[..rest.find(['}', ':'])?];
                    (is_index(name) && !relabelled(name)).then(|| name.to_owned())
                })
            }
            TokenTree::Punct(_) => None,
        })
}
