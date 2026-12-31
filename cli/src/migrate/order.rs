//! The order in which the code of an element's attributes runs.
//!
//! Classes run first, then the id, then the named attributes as written, in Maud and in
//! Locksley (keep in sync with `attrs` in `macros/src/generate.rs`). A `class={ .. }` that
//! becomes `.{ .. }` therefore runs earlier, which shows if its code and that of another
//! attribute use the same changing state.

use locksley_fmt::FileError;
use locksley_syntax::ast::{
    Attribute, AttributeType, Element, ElementBody, ElementId, HtmlNameOrMarkup, IdRefValue,
    Markup, NoElement,
};

use super::differences::is_class_constant;
use crate::{
    calls::Call,
    elements::{self, attribute_start},
};

/// The attributes of an element that run code.
pub(crate) struct Head {
    /// Their names in lower case, in the order in which they run. Classes are `class`, the id
    /// is `id`.
    running: Vec<String>,
    /// The offset of the first attribute in the file.
    at: usize,
}

/// A block that runs before attributes that it ran after.
pub(crate) struct Moved {
    /// `class` or `id`.
    pub(crate) block: &'static str,
    pub(crate) before: Vec<String>,
    pub(crate) at: usize,
}

/// The heads of the first of `calls` and of the others, which are nested in it. Their order does
/// not depend on that of an element's attributes, so the heads before and after a conversion
/// correspond one to one.
pub(crate) fn heads(text: &str, calls: &[Call]) -> Vec<Head> {
    let mut found = Vec::new();
    if !calls.is_empty() {
        add_heads(text, calls, 0, &mut found);
    }
    found
}

fn add_heads(text: &str, calls: &[Call], index: usize, found: &mut Vec<Head>) {
    let call = &calls[index];
    let Ok(parsed) = call.parse(text) else {
        return;
    };
    let base = call.open() + 1;
    // Where each attribute starts, with the index of its element's head and its name, and where
    // each element's body starts. In source order.
    let mut places: Vec<(usize, Option<(usize, String)>)> = Vec::new();
    elements::walk(&parsed.template.markups, (), &mut |element, ()| {
        let starts = element.attrs.iter().map(|attribute| {
            let place = (found.len(), name(attribute));
            (base + attribute_start(attribute), Some(place))
        });
        places.extend(starts);
        let body = match &element.body {
            ElementBody::Block(block) => block.brace.token.span.open(),
            ElementBody::Void(semi) => semi.token.span,
            ElementBody::VoidSlash(slash) => slash.token.span,
        };
        places.push((base + body.byte_range().start, None));
        found.push(head(element, base));
    });
    let place = |start: usize| {
        let after = places.partition_point(|(at, _)| *at <= start);
        after
            .checked_sub(1)
            .and_then(|index| places[index].1.clone())
    };

    // Those directly in this one: the calls are in source order.
    let mut children: Vec<usize> = Vec::new();
    let mut end = 0;
    for (child, nested) in calls.iter().enumerate().skip(index + 1) {
        if nested.start() >= call.end() {
            break;
        }
        if nested.start() >= end {
            end = nested.end();
            children.push(child);
        }
    }
    children.sort_by_cached_key(|child| place(calls[*child].start()));
    for child in children {
        add_heads(text, calls, child, found);
    }
}

fn head(element: &Element, base: usize) -> Head {
    let mut attributes: Vec<&Attribute> = element
        .attrs
        .iter()
        .filter(|attribute| runs(attribute))
        .collect();
    attributes.sort_by_key(|attribute| match attribute {
        Attribute::Class { .. } => 0,
        Attribute::Id { .. } => 1,
        Attribute::Named { .. } => 2,
    });
    Head {
        running: attributes.into_iter().map(name).collect(),
        at: element
            .attrs
            .first()
            .map_or(base, |first| base + attribute_start(first)),
    }
}

fn name(attribute: &Attribute) -> String {
    match attribute {
        Attribute::Class { .. } => "class".to_owned(),
        Attribute::Id { .. } => "id".to_owned(),
        Attribute::Named { name, .. } => name.to_string().to_ascii_lowercase(),
    }
}

/// Whether `attribute` runs code of the author's.
fn runs(attribute: &Attribute) -> bool {
    match attribute {
        Attribute::Class { name, toggler, .. } => {
            toggler.is_some()
                || matches!(name, HtmlNameOrMarkup::Markup(markup) if markup_runs(markup))
        }
        Attribute::Id { id, .. } => match id {
            ElementId::Value(IdRefValue::Name(name)) => name.plain().is_none(),
            ElementId::Value(IdRefValue::Splice { .. }) => true,
            ElementId::Markup(markup) => markup_runs(markup),
        },
        Attribute::Named { attr_type, .. } => match attr_type {
            AttributeType::Normal { value, .. } => markup_runs(value),
            AttributeType::Optional { .. } => true,
            AttributeType::Empty(toggler) => toggler.is_some(),
            // Maud has none of these; the fixes write the first two for literals.
            AttributeType::IdRef { .. }
            | AttributeType::IdRefList { .. }
            | AttributeType::Js { .. }
            | AttributeType::Signal { .. } => false,
        },
    }
}

fn markup_runs(markup: &Markup<NoElement>) -> bool {
    match markup {
        Markup::Splice { .. } => !is_class_constant(markup),
        Markup::ControlFlow(_) => true,
        _ => elements::branches(markup).into_iter().any(markup_runs),
    }
}

/// The blocks that moved between `before` and `after`, the heads of one template.
pub(crate) fn moved(before: &[Head], after: &[Head]) -> Result<Vec<Moved>, FileError> {
    if before.len() != after.len() {
        return Err(FileError::Internal("the number of elements changed".into()));
    }
    let mut moved = Vec::new();
    for (old, new) in before.iter().zip(after) {
        let place = |name: &str| new.running.iter().position(|other| other == name);
        for block in ["class", "id"] {
            let Some(index) = old.running.iter().position(|name| name == block) else {
                continue;
            };
            let mut passed: Vec<String> = Vec::new();
            for name in &old.running[..index] {
                if place(name) > place(block) && !passed.contains(name) {
                    passed.push(name.clone());
                }
            }
            if !passed.is_empty() {
                moved.push(Moved {
                    block,
                    before: passed,
                    at: new.at,
                });
            }
        }
    }
    Ok(moved)
}
