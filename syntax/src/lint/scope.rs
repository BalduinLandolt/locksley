//! What is known about the names in scope.

use syn::{Expr, FnArg, Local, Pat, PatIdent, Signature, Type};

use super::expr::{self, is_enumerated, outcomes, strip};

/// What a name stands for, as far as the syntax says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Binding {
    /// Text: `&str` or `String`.
    Str,
    /// Text that starts like a URL outside the app's pages: a fragment, a query, a scheme.
    OtherUrl,
    /// `f32` or `f64`.
    Float,
    /// Only constants of the module `class` or `id`; holds the first one as written.
    Constant(String),
    /// The index of an `.enumerate()` loop.
    LoopIndex,
    Other,
}

impl Binding {
    pub(super) fn is_text(&self) -> bool {
        matches!(self, Self::Str | Self::OtherUrl)
    }
}

/// The names in scope at a place in a function, the innermost last.
///
/// A name that is not in it is unknown and never reported.
#[derive(Debug, Clone, Default)]
pub struct Scope {
    names: Vec<(String, Binding)>,
}

impl Scope {
    /// The scope at the start of a function's body.
    pub fn of_function(signature: &Signature) -> Self {
        let mut scope = Self::default();
        for input in &signature.inputs {
            if let FnArg::Typed(input) = input {
                scope.bind_typed(&input.pat, &input.ty);
            }
        }
        scope
    }

    /// A mark for [`leave`](Self::leave), taken where a block starts.
    pub fn enter(&self) -> usize {
        self.names.len()
    }

    /// Drops the names bound since `mark`.
    pub fn leave(&mut self, mark: usize) {
        self.names.truncate(mark);
    }

    pub(super) fn get(&self, name: &str) -> Option<&Binding> {
        self.names
            .iter()
            .rev()
            .find(|(bound, _)| bound == name)
            .map(|(_, binding)| binding)
    }

    /// Binds the names of `let pattern = value`.
    pub fn bind_local(&mut self, local: &Local) {
        match &local.init {
            Some(init) => self.bind_value(&local.pat, &init.expr),
            None => self.bind(&local.pat),
        }
    }

    /// Binds the names of a pattern whose value is not known.
    pub fn bind(&mut self, pattern: &Pat) {
        match pattern {
            Pat::Type(typed) => self.bind_typed(&typed.pat, &typed.ty),
            _ => self.bind_all(pattern),
        }
    }

    /// Binds the names of `for pattern in iterator`.
    pub fn bind_loop(&mut self, pattern: &Pat, iterator: &Expr) {
        self.bind_all(pattern);
        if is_enumerated(iterator)
            && let Pat::Tuple(tuple) = strip_pattern(pattern)
            && let Some(Pat::Ident(index)) = tuple.elems.first()
        {
            self.names
                .push((index.ident.to_string(), Binding::LoopIndex));
        }
    }

    /// Binds the names of every `let` in the condition of an `if` or a `while`.
    pub fn bind_condition(&mut self, condition: &Expr) {
        match condition {
            Expr::Let(let_expr) => self.bind(&let_expr.pat),
            Expr::Binary(binary) => {
                self.bind_condition(&binary.left);
                self.bind_condition(&binary.right);
            }
            _ => {}
        }
    }

    fn bind_typed(&mut self, pattern: &Pat, ty: &Type) {
        match strip_pattern(pattern) {
            Pat::Ident(ident) => self.push(ident, expr::binding_of_type(ty)),
            pattern => self.bind_all(pattern),
        }
    }

    fn bind_value(&mut self, pattern: &Pat, value: &Expr) {
        let values = outcomes(value, self);
        match strip_pattern(pattern) {
            Pat::Type(_) => self.bind(pattern),
            Pat::Ident(ident) => {
                let binding = expr::common(&values);
                self.push(ident, binding);
            }
            Pat::Tuple(tuple) => {
                // The names are bound together: none of the values sees them.
                let mut bound = Vec::new();
                for (index, part) in tuple.elems.iter().enumerate() {
                    let parts: Option<Vec<(&Expr, Self)>> = values
                        .iter()
                        .map(|(value, scope)| match strip(value) {
                            Expr::Tuple(value) if value.elems.len() == tuple.elems.len() => {
                                Some((value.elems.get(index)?, scope.clone()))
                            }
                            _ => None,
                        })
                        .collect();
                    match (part, parts) {
                        (Pat::Ident(ident), Some(parts)) => {
                            bound.push((ident.ident.to_string(), expr::common(&parts)));
                        }
                        _ => {
                            let mut inner = Self::default();
                            inner.bind_all(part);
                            bound.extend(inner.names);
                        }
                    }
                }
                self.names.extend(bound);
            }
            pattern => self.bind_all(pattern),
        }
    }

    fn push(&mut self, ident: &PatIdent, binding: Binding) {
        self.names.push((ident.ident.to_string(), binding));
        if let Some((_, pattern)) = &ident.subpat {
            self.bind_all(pattern);
        }
    }

    /// Binds every name of `pattern` as [`Binding::Other`].
    fn bind_all(&mut self, pattern: &Pat) {
        match pattern {
            Pat::Ident(ident) => self.push(ident, Binding::Other),
            Pat::Tuple(tuple) => tuple.elems.iter().for_each(|part| self.bind_all(part)),
            Pat::TupleStruct(tuple) => tuple.elems.iter().for_each(|part| self.bind_all(part)),
            Pat::Slice(slice) => slice.elems.iter().for_each(|part| self.bind_all(part)),
            Pat::Struct(fields) => {
                for field in &fields.fields {
                    self.bind_all(&field.pat);
                }
            }
            Pat::Or(or) => or.cases.iter().for_each(|case| self.bind_all(case)),
            Pat::Guard(guarded) => {
                self.bind_all(&guarded.pat);
                self.bind_condition(&guarded.guard);
            }
            Pat::Paren(paren) => self.bind_all(&paren.pat),
            Pat::Reference(reference) => self.bind_all(&reference.pat),
            Pat::Type(typed) => self.bind_all(&typed.pat),
            _ => {}
        }
    }
}

fn strip_pattern(mut pattern: &Pat) -> &Pat {
    loop {
        pattern = match pattern {
            Pat::Paren(paren) => &paren.pat,
            Pat::Reference(reference) => &reference.pat,
            _ => return pattern,
        };
    }
}
