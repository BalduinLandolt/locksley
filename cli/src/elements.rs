//! Walking the elements of a template.

use locksley_syntax::ast::{
    Attribute, Block, ControlFlowKind, Element, ElementBody, IfExpr, IfOrBlock, Markup, Markups,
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
    match markup {
        Markup::Block(block) => walk_block(block, context, visit),
        Markup::Element(element) => {
            let inside = visit(element, context);
            if let ElementBody::Block(block) = &element.body {
                walk_block(block, inside, visit);
            }
        }
        Markup::ControlFlow(control_flow) => match &control_flow.kind {
            ControlFlowKind::Let(_) => {}
            ControlFlowKind::If(if_expr) => walk_if(if_expr, context, visit),
            ControlFlowKind::For(for_expr) => walk_block(&for_expr.body, context, visit),
            ControlFlowKind::While(while_expr) => walk_block(&while_expr.body, context, visit),
            ControlFlowKind::Match(match_expr) => {
                for arm in &match_expr.arms {
                    walk_markup(&arm.body, context, visit);
                }
            }
        },
        Markup::StrayKeyword { markup, .. } => walk_markup(markup, context, visit),
        Markup::Lit(_) | Markup::Splice { .. } | Markup::Semi(_) | Markup::Error(_) => {}
    }
}

fn walk_block<C: Copy, F: FnMut(&Element, C) -> C>(
    block: &Block<Element>,
    context: C,
    visit: &mut F,
) {
    walk(&block.markups, context, visit);
}

fn walk_if<C: Copy, F: FnMut(&Element, C) -> C>(
    if_expr: &IfExpr<Element>,
    context: C,
    visit: &mut F,
) {
    walk_block(&if_expr.then_branch, context, visit);
    if let Some((_, _, branch)) = &if_expr.else_branch {
        match &**branch {
            IfOrBlock::If(if_expr) => walk_if(if_expr, context, visit),
            IfOrBlock::Block(block) => walk_block(block, context, visit),
        }
    }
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
