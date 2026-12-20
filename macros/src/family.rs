//! Id families in generated code: the call of a family's function.
//!
//! A family `user-(i64)-access` is declared by `ids!` as the function `id::user___access`
//! ([`locksley_syntax::names::family_fn_name`]). A use in a template, in `js!` or in `id!`
//! expands to a call of it, with the expression of each hole as an argument. The call is
//! spanned at the first token of the name, so rustc's errors (an unknown shape, the wrong
//! number of holes, a value of the wrong type) point into the template.

use locksley_syntax::{ast::IdName, names};
use proc_macro2::{Ident, TokenStream};
use quote::quote_spanned;

/// `id::function(holes..)` for an id family written as `name`, or `None` when the name has
/// no hole or breaks a rule of a shape (the check reports that).
pub(crate) fn call(name: &IdName) -> Option<TokenStream> {
    let segments = names::family_segments(name).ok()?;
    let holes = names::hole_count(&segments);
    if holes == 0 || holes > names::MAX_HOLES {
        return None;
    }
    let span = names::first_span_of_id(name);
    let module = Ident::new("id", span);
    let function = Ident::new(&names::family_fn_name(&segments), span);
    let args = name
        .holes()
        .filter_map(|hole| hole.expr.as_ref().map(|expr| &expr.node));
    Some(quote_spanned! {span=> #module::#function(#(#args),*)})
}
