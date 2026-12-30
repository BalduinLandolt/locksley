//! The fixes that write the head of an element in the decided order: for ids and classes
//! after named attributes, and for literal `id` and `class` attributes.

use std::{borrow::Cow, ops::Range};

use super::{Checker, Kind, forgotten_list, range};
use crate::{
    ast::{Attribute, Element},
    diagnostic::Fix,
    trivia::{comment_length, comments, comments_in},
};

/// An attribute with the comments that move with it.
struct Item<'s> {
    named: bool,
    text: Cow<'s, str>,
    before: Vec<&'s str>,
    /// The comments after it, up to the end of its last line.
    after: Vec<&'s str>,
}

impl Checker<'_> {
    /// The fix that writes the attributes of `element` from `first` (the first named one) on
    /// in the decided order: ids and classes, then named attributes, each group in source
    /// order. `None` without source text.
    pub(super) fn reorder(&self, element: &Element, first: usize) -> Option<Fix> {
        self.rewrite(element, first, None)
    }

    /// The fix that writes the attribute `class=".."` or `id=".."` (`kind`) at `index` as
    /// `.name`s or `#name` before the named attributes. `names` are its names as
    /// [`Kind::written`] gives them, or the block of `class={ .. }` after the sigil.
    ///
    /// `None` without names, where a comment would be lost, where the head has another
    /// class (for `class`) or id (for `id`), since the browser takes the first of two
    /// attributes, or where it is unclear which id is the element's.
    pub(super) fn literal_attribute(
        &self,
        element: &Element,
        index: usize,
        kind: Kind,
        names: &[(String, bool)],
    ) -> Option<Fix> {
        // The macros have no text, and no use for the work below.
        self.template?;
        let attrs = &element.attrs;
        let same = |attr: &Attribute| match attr {
            Attribute::Class { .. } => matches!(kind, Kind::Class),
            Attribute::Id { .. } => matches!(kind, Kind::Id),
            Attribute::Named { name, .. } => name.to_string().eq_ignore_ascii_case(kind.word()),
        };
        if names.is_empty() || attrs.iter().filter(|attr| same(attr)).count() > 1 {
            return None;
        }
        let first = attrs
            .iter()
            .position(|attr| matches!(attr, Attribute::Named { .. }))?;
        let ids = attrs
            .iter()
            .filter(|attr| matches!(attr, Attribute::Id { .. }));
        let misplaced = attrs[first..]
            .iter()
            .find(|attr| !matches!(attr, Attribute::Named { .. }));
        if ids.count() > 1 || misplaced.is_some_and(|attr| forgotten_list(attrs, attr).is_some()) {
            return None;
        }
        // Spaces between the names: `.mt-4."x"` does not lex. The formatter removes the others.
        let (forms, checked): (Vec<&str>, Vec<bool>) = names
            .iter()
            .map(|(form, checked)| (form.as_str(), checked))
            .unzip();
        let fix = self.rewrite(element, first, Some((index, forms.join(" "))))?;
        Some(fix.mark_unchecked(checked.contains(&false)))
    }

    /// [`Checker::reorder`], with the attribute at an index replaced by classes or an id.
    fn rewrite(
        &self,
        element: &Element,
        first: usize,
        mut replaced: Option<(usize, String)>,
    ) -> Option<Fix> {
        let source = self.source()?;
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
            let text = &source[at];
            let new = replaced.take_if(|(replaced, _)| *replaced == index);
            if let Some((_, new)) = &new
                && comments(text)? != comments(new)?
            {
                return None;
            }
            items.push(Item {
                named: new.is_none() && matches!(attr, Attribute::Named { .. }),
                text: new.map_or(Cow::Borrowed(text), |(_, new)| Cow::Owned(new)),
                before: texts(std::mem::replace(&mut before, next_before)),
                after: texts(after),
            });
        }
        items.sort_by_key(|item| item.named);

        let mut replacement = String::new();
        for item in &items {
            let before = item.before.iter().copied();
            let after = item.after.iter().copied();
            let pieces = before.chain([item.text.as_ref()]).chain(after);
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
            unchecked: false,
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
