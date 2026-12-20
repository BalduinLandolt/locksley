//! Scanning trivia (the whitespace and comments before a token) into comments and line
//! breaks.

/// A comment found in trivia.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Comment<'a> {
    /// The comment's text. A `//` comment ends before its newline, without trailing
    /// whitespace; a block comment runs from `/*` to its `*/` (nested comments included).
    pub text: &'a str,
    /// The whitespace before the comment holds a newline.
    pub newline_before: bool,
    /// The whitespace before the comment holds at least two newlines (a blank line).
    pub blank_before: bool,
}

impl Comment<'_> {
    /// A `//` comment, which always ends its line.
    pub fn is_line(&self) -> bool {
        self.text.starts_with("//")
    }
}

/// The comments of one trivia string and the line breaks after the last of them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Gap<'a> {
    pub comments: Vec<Comment<'a>>,
    /// The whitespace after the last comment (or the whole trivia, if it holds none)
    /// holds a newline.
    pub newline_before_end: bool,
    /// The same whitespace holds at least two newlines (a blank line).
    pub blank_before_end: bool,
}

impl Gap<'_> {
    /// The gap ends its line: the last comment is a `//` comment or a newline follows.
    pub fn ends_line(&self) -> bool {
        self.newline_before_end || self.comments.last().is_some_and(Comment::is_line)
    }
}

/// True if `trivia` holds a comment.
pub(crate) fn has_comment(trivia: &str) -> bool {
    trivia.contains("//") || trivia.contains("/*")
}

/// True if `trivia` holds a blank line anywhere.
pub(crate) fn has_blank_line(trivia: &str) -> bool {
    let gap = scan(trivia);
    gap.blank_before_end || gap.comments.iter().any(|comment| comment.blank_before)
}

/// Splits trivia into comments. Trivia holds only whitespace and comments (the lexer
/// guarantees it); any other character is kept as part of a comment so that no text is
/// ever lost.
pub(crate) fn scan(trivia: &str) -> Gap<'_> {
    let bytes = trivia.as_bytes();
    let mut gap = Gap::default();
    let mut newlines = 0usize;
    let mut index = 0;
    while index < bytes.len() {
        let rest = &trivia[index..];
        let Some(ch) = rest.chars().next() else {
            break;
        };
        if ch.is_whitespace() {
            if ch == '\n' {
                newlines += 1;
            }
            index += ch.len_utf8();
            continue;
        }
        let length = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            block_comment_length(rest)
        } else {
            rest.find(char::is_whitespace).unwrap_or(rest.len())
        };
        let mut text = &rest[..length];
        if text.starts_with("//") {
            text = text.trim_end();
        }
        gap.comments.push(Comment {
            text,
            newline_before: newlines > 0,
            blank_before: newlines > 1,
        });
        newlines = 0;
        index += length;
    }
    gap.newline_before_end = newlines > 0;
    gap.blank_before_end = newlines > 1;
    gap
}

/// The length of the block comment at the start of `text` (nested comments included), or
/// the whole text if it is not closed.
fn block_comment_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut index = 0;
    while index + 1 < bytes.len() {
        match (bytes[index], bytes[index + 1]) {
            (b'/', b'*') => {
                depth += 1;
                index += 2;
            }
            (b'*', b'/') => {
                depth -= 1;
                index += 2;
                if depth == 0 {
                    return index;
                }
            }
            _ => index += 1,
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_comments_and_line_breaks() {
        let gap = scan(" // a  \n\n  /* b /* c */ */ \n");
        let texts: Vec<&str> = gap.comments.iter().map(|comment| comment.text).collect();
        assert_eq!(texts, ["// a", "/* b /* c */ */"]);
        assert!(!gap.comments[0].newline_before);
        assert!(gap.comments[1].blank_before);
        assert!(gap.newline_before_end);
        assert!(!gap.blank_before_end);
    }

    #[test]
    fn blank_lines() {
        assert!(has_blank_line("\n\n  "));
        assert!(!has_blank_line("\n  "));
        assert!(has_blank_line("\n  // a\n\n"));
        assert!(!has_blank_line(" // a\n"));
    }
}
