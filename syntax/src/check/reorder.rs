//! The fix for ids and classes after named attributes: the source text in the decided order.

use std::ops::Range;

use super::{Checker, range};
use crate::{
    ast::{Attribute, Element},
    diagnostic::Fix,
    print::print,
    trivia::{comment_length, comments_in},
};

/// An attribute with the comments that move with it.
struct Item<'s> {
    named: bool,
    text: &'s str,
    before: Vec<&'s str>,
    /// The comments after it, up to the end of its last line.
    after: Vec<&'s str>,
}

impl Checker<'_> {
    /// The fix that writes the attributes of `element` from `first` (the first named one) on
    /// in the decided order: ids and classes, then named attributes, each group in source
    /// order. `None` without source text.
    pub(super) fn reorder(&self, element: &Element, first: usize) -> Option<Fix> {
        let template = self.template?;
        let source = self.source.get_or_init(|| print(template));
        let bytes = |attr: &Attribute| {
            range(attr).map(|(start, end)| start.byte_range().start..end.byte_range().end)
        };
        let mut end = match first.checked_sub(1) {
            Some(before) => bytes(&element.attrs[before])?.end,
            None => range(element.name.as_ref()?)?.1.byte_range().end,
        };
        // The comments at the end of the line belong to what stands before `first`.
        let (kept, mut before) = split(source, end, bytes(&element.attrs[first])?.start);
        let start = kept.last().map_or(end, |comment| comment.end);
        let mut after_line_comment = kept
            .last()
            .is_some_and(|comment| source[comment.clone()].starts_with("//"));

        let mut items: Vec<Item<'_>> = Vec::new();
        let texts = |ranges: Vec<Range<usize>>| -> Vec<&str> {
            ranges.into_iter().map(|range| &source[range]).collect()
        };
        for (index, attr) in element.attrs.iter().enumerate().skip(first) {
            let at = bytes(attr)?;
            let next = match element.attrs.get(index + 1) {
                Some(next) => bytes(next)?.start,
                // The gap in front of the body.
                None => {
                    let rest = &source[at.end..];
                    at.end + rest.len() - skip_gap(rest).len()
                }
            };
            let (after, next_before) = split(source, at.end, next);
            end = after.last().map_or(at.end, |comment| comment.end);
            items.push(Item {
                named: matches!(attr, Attribute::Named { .. }),
                text: &source[at],
                before: texts(std::mem::replace(&mut before, next_before)),
                after: texts(after),
            });
        }
        items.sort_by_key(|item| item.named);

        let mut replacement = String::new();
        for item in &items {
            let pieces = item.before.iter().chain([&item.text]).chain(&item.after);
            for (index, piece) in pieces.enumerate() {
                // A line comment before an item had a line of its own, which a suppression
                // comment needs.
                let own_line = index < item.before.len() && piece.starts_with("//");
                replacement.push(if after_line_comment || own_line {
                    '\n'
                } else {
                    ' '
                });
                replacement.push_str(piece);
                after_line_comment = piece.starts_with("//");
            }
        }
        if after_line_comment && !source[end..].starts_with('\n') {
            replacement.push('\n');
        }
        Some(Fix {
            range: start..end,
            replacement,
        })
    }
}

/// The comments of the gap from `start` to `end`: those at the end of the line on which it
/// starts, and the others.
fn split(source: &str, start: usize, end: usize) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let gap = &source[start..end];
    let mut comments = comments_in(gap);
    let mut at = 0;
    let mut same_line = 0;
    for comment in &comments {
        if gap[at..comment.start].contains('\n') {
            break;
        }
        at = comment.end;
        same_line += 1;
    }
    let ends_line = gap[at..]
        .trim_start_matches([' ', '\t', '\r'])
        .starts_with('\n');
    let others = comments.split_off(if ends_line { same_line } else { 0 });
    let shift = |comments: Vec<Range<usize>>| {
        comments
            .into_iter()
            .map(|comment| start + comment.start..start + comment.end)
            .collect()
    };
    (shift(comments), shift(others))
}

/// `text` without the whitespace and comments at its start.
fn skip_gap(text: &str) -> &str {
    let mut rest = text.trim_start();
    while let Some(length) = comment_length(rest) {
        rest = rest[length..].trim_start();
    }
    rest
}
