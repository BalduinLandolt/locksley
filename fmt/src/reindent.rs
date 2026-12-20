//! Moving the continuation lines of multi-line Rust fragments.
//!
//! A fragment is printed verbatim. When the line it starts on gets a new indent, its
//! continuation lines move by the same number of columns, so its inner layout stays as
//! written. A line that starts inside a token (a multi-line string literal) is not
//! moved, and blank lines are not touched. If a line has fewer leading spaces than must
//! be removed, the whole fragment stays verbatim.

use std::ops::Range;

/// Moves the continuation lines of `text` by `delta` columns. `in_token` holds the byte
/// ranges (relative to `text`) of tokens that may span lines; a line starting inside one
/// is left alone.
pub(crate) fn reindent(text: &str, delta: isize, in_token: &[Range<usize>]) -> String {
    if delta == 0 || !text.contains('\n') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut line_start = 0;
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let movable = index > 0
            && !line.trim().is_empty()
            && !in_token
                .iter()
                .any(|range| range.start < line_start && line_start < range.end);
        if movable {
            if delta > 0 {
                out.extend(std::iter::repeat_n(' ', delta.unsigned_abs()));
                out.push_str(line);
            } else {
                let remove = delta.unsigned_abs();
                let spaces = line.len() - line.trim_start_matches(' ').len();
                if spaces < remove {
                    return text.to_owned();
                }
                out.push_str(&line[remove..]);
            }
        } else {
            out.push_str(line);
        }
        line_start += line.len() + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_continuation_lines() {
        assert_eq!(reindent("f(\n    a,\n)", 4, &[]), "f(\n        a,\n    )");
        assert_eq!(reindent("f(\n    a,\n  )", -2, &[]), "f(\n  a,\n)");
    }

    #[test]
    fn keeps_blank_lines_and_tokens() {
        assert_eq!(reindent("f(\n\n  a)", 2, &[]), "f(\n\n    a)");
        let text = "f(\"x\ny\",\n  a)";
        let literal = Range { start: 2, end: 7 };
        assert_eq!(reindent(text, 2, &[literal]), "f(\"x\ny\",\n    a)");
    }

    #[test]
    fn stays_verbatim_without_enough_spaces() {
        assert_eq!(reindent("f(\n a)", -2, &[]), "f(\n a)");
    }
}
