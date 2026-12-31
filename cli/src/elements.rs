//! Walking the elements of a template.

use locksley_syntax::ast::{
    Attribute, ControlFlowKind, Element, ElementBody, IfExpr, IfOrBlock, Markup, Markups,
};
use locksley_syntax::names;

/// Calls `visit` for each element under `markups`, in source order, with the context of its
/// place; what it returns is the context of the element's children.
pub(crate) fn walk<C: Copy, F: FnMut(&Element, C) -> C>(
    markups: &Markups<Element>,
    context: C,
    visit: &mut F,
) {
    for markup in &markups.markups {
        walk_markup(markup, context, visit);
    }
}

fn walk_markup<C: Copy, F: FnMut(&Element, C) -> C>(
    markup: &Markup<Element>,
    context: C,
    visit: &mut F,
) {
    if let Markup::Element(element) = markup {
        let inside = visit(element, context);
        if let ElementBody::Block(block) = &element.body {
            walk(&block.markups, inside, visit);
        }
    }
    for markup in branches(markup) {
        walk_markup(markup, context, visit);
    }
}

/// What is directly in a block or in the control flow `markup`, without what is in elements.
pub(crate) fn branches<E>(markup: &Markup<E>) -> Vec<&Markup<E>> {
    match markup {
        Markup::Block(block) => block.markups.markups.iter().collect(),
        Markup::ControlFlow(control_flow) => match &control_flow.kind {
            ControlFlowKind::Let(_) => Vec::new(),
            ControlFlowKind::If(if_expr) => if_branches(if_expr),
            ControlFlowKind::For(for_expr) => for_expr.body.markups.markups.iter().collect(),
            ControlFlowKind::While(while_expr) => while_expr.body.markups.markups.iter().collect(),
            ControlFlowKind::Match(match_expr) => {
                match_expr.arms.iter().map(|arm| &arm.body).collect()
            }
        },
        Markup::StrayKeyword { markup, .. } => vec![markup],
        Markup::Element(_)
        | Markup::Lit(_)
        | Markup::Splice { .. }
        | Markup::Semi(_)
        | Markup::Error(_) => Vec::new(),
    }
}

fn if_branches<E>(if_expr: &IfExpr<E>) -> Vec<&Markup<E>> {
    let mut branches: Vec<&Markup<E>> = if_expr.then_branch.markups.markups.iter().collect();
    match if_expr.else_branch.as_ref().map(|(_, _, branch)| &**branch) {
        Some(IfOrBlock::If(if_expr)) => branches.extend(if_branches(if_expr)),
        Some(IfOrBlock::Block(block)) => branches.extend(&block.markups.markups),
        None => {}
    }
    branches
}

/// Where an attribute starts: at its `.`, its `#` or its name.
pub(crate) fn attribute_start(attribute: &Attribute) -> usize {
    let span = match attribute {
        Attribute::Class { dot, .. } => dot.token.span,
        Attribute::Id { pound, .. } => pound.token.span,
        Attribute::Named { name, .. } => names::first_span(name),
    };
    span.byte_range().start
}
