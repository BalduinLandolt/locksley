//! The formatter for Locksley templates: formats every `html!` and `html_lazy!` body in
//! a Rust source file and leaves everything else byte for byte as it is.
//!
//! It changes only whitespace and the placement of comments, never a token, and leaves a
//! template unchanged (reported as a [`Problem`]) when it cannot format it safely. What
//! is formatted, the full policy and the safety checks:
//! <https://balduinlandolt.github.io/locksley/reference/formatting.html>.

mod comments;
mod find;
mod joins;
mod layout;
mod reindent;
mod verify;

use std::fmt::{self, Display, Formatter};

use find::Invocation;

/// Formatting options.
#[derive(Debug, Clone)]
pub struct Options {
    /// The maximum line width in chars.
    pub max_width: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self { max_width: 100 }
    }
}

/// The result of formatting a file.
#[derive(Debug, Clone)]
pub struct Formatted {
    /// The formatted file. Templates with problems are unchanged.
    pub output: String,
    /// One entry per problem; each belongs to a template that was left unchanged.
    pub problems: Vec<Problem>,
}

/// A problem in one template, which was left unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// 1-based line in the file.
    pub line: usize,
    /// 1-based column (in chars).
    pub column: usize,
    /// What is wrong.
    pub message: String,
}

impl Display for Problem {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

/// A file that cannot be formatted at all. It stays unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    /// The file does not lex as Rust.
    Lex {
        /// 1-based line, when known.
        line: Option<usize>,
        /// 1-based column (in chars), when known.
        column: Option<usize>,
        /// The lexer's message, or what to do about a reserved prefix.
        message: String,
    },
    /// The file contains a carriage return (`\r`).
    CarriageReturn,
    /// The file starts with a byte order mark.
    ByteOrderMark,
    /// The formatter failed (a bug); the file is left unchanged.
    Internal(String),
}

impl Display for FileError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lex { message, .. } => write!(f, "the file does not lex as Rust: {message}"),
            Self::CarriageReturn => f.write_str("the file contains `\\r` (CRLF line endings)"),
            Self::ByteOrderMark => f.write_str("the file starts with a byte order mark"),
            Self::Internal(error) => {
                write!(
                    f,
                    "internal formatter error: {error}; the file is left unchanged"
                )
            }
        }
    }
}

impl std::error::Error for FileError {}

/// The deepest bracket nesting (`{}`, `()`, `[]`) a template may have. Deeper templates
/// are reported and left unchanged: the parser recurses per level.
pub const MAX_DEPTH: usize = 128;

/// The most token trees a template may have. Larger templates are reported and left
/// unchanged.
///
/// The parser and the printer can recurse once per token (`!!!!x`, long `@else if`
/// chains); this bound keeps that recursion well inside the formatting thread's stack (a
/// debug build overflows 64 MiB at about 15000 nested `!`). Large real templates have
/// about 2100.
pub const MAX_TOKENS: usize = 20_000;

/// The stack of the thread that formats a file (the parser and the printer recurse per
/// nesting level and in some constructs per token). Reserved, not committed, memory.
const STACK_SIZE: usize = 256 << 20;

/// The most passes over a file; formatting stops early once a pass changes nothing.
const MAX_PASSES: usize = 4;

/// Formats every template in a Rust source file.
///
/// Problem positions refer to `source`. The work runs on its own thread with a large
/// stack, which also drops `proc-macro2`'s source map for this call when it ends.
///
/// # Errors
///
/// A [`FileError`] if the file does not lex, has a byte order mark or a `\r`, or the
/// formatter fails; the file is then not formatted at all.
pub fn format_file(source: &str, options: &Options) -> Result<Formatted, FileError> {
    if source.starts_with('\u{feff}') {
        return Err(FileError::ByteOrderMark);
    }
    if source.contains('\r') {
        return Err(FileError::CarriageReturn);
    }
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new()
            .name("locksley-fmt".into())
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, || format_checked(source, options))
            .map_err(|error| FileError::Internal(format!("cannot start a thread: {error}")))?;
        worker
            .join()
            .map_err(|_| FileError::Internal("the formatter panicked".into()))?
    })
}

/// The byte ranges (`{` to `}` inclusive) of the templates [`format_file`] formats, by
/// the discovery rules of the book's "What is formatted", in source order.
///
/// For tests (the corpus test checks the text outside these ranges). Unlike
/// [`format_file`] it runs on the caller's thread.
#[doc(hidden)]
pub fn find_templates(source: &str) -> Result<Vec<std::ops::Range<usize>>, FileError> {
    let invocations = find::find(source).map_err(|error| lex_error(error, source))?;
    Ok(invocations
        .into_iter()
        .map(|invocation| invocation.open..invocation.close + 1)
        .collect())
}

/// Formats until a pass changes nothing, so the result is idempotent by construction:
/// the last pass formatted the output and left it as it is. Each pass verifies every
/// template it changes (`verify.rs`). If the passes do not settle, the file is left
/// unchanged and the templates that kept changing are reported.
fn format_checked(source: &str, options: &Options) -> Result<Formatted, FileError> {
    let originals = find::find(source).map_err(|error| lex_error(error, source))?;
    let mut current = source.to_owned();
    for _ in 0..MAX_PASSES {
        let pass = format_pass(&current, options)?;
        // Formatting never adds or removes a template; if it seems to, give up.
        if pass.count != originals.len() {
            break;
        }
        if pass.output == current {
            return Ok(Formatted {
                output: current,
                problems: locate(source, &originals, pass.problems),
            });
        }
        current = pass.output;
    }

    let first = format_pass(source, options)?;
    let mut problems = first.problems;
    problems.extend(first.changed.into_iter().map(|index| RawProblem {
        invocation: index,
        offset: 0,
        message: internal_message("not idempotent"),
    }));
    Ok(Formatted {
        output: source.to_owned(),
        problems: locate(source, &originals, problems),
    })
}

/// A problem in the `invocation`-th template, `offset` bytes after its `{`.
struct RawProblem {
    invocation: usize,
    offset: usize,
    message: String,
}

/// Turns raw problems into positions in `source`. Templates with problems are never
/// changed, so an offset inside one is the same in every pass.
fn locate(source: &str, invocations: &[Invocation], raw: Vec<RawProblem>) -> Vec<Problem> {
    let mut problems: Vec<Problem> = raw
        .into_iter()
        .map(|problem| {
            let open = invocations
                .get(problem.invocation)
                .map_or(0, |invocation| invocation.open);
            let (line, column) = position(source, open + problem.offset);
            Problem {
                line,
                column,
                message: problem.message,
            }
        })
        .collect();
    problems.sort_by_key(|problem| (problem.line, problem.column));
    problems
}

/// The result of one pass over a file.
struct Pass {
    output: String,
    problems: Vec<RawProblem>,
    /// The indexes of the templates that changed.
    changed: Vec<usize>,
    /// The number of templates.
    count: usize,
}

/// Formats each template in source order. A template is laid out against the text
/// formatted so far, so it sees the new position of anything before it on its line.
fn format_pass(text: &str, options: &Options) -> Result<Pass, FileError> {
    let invocations = find::find(text).map_err(|error| lex_error(error, text))?;
    let mut output = String::with_capacity(text.len());
    let mut problems = Vec::new();
    let mut changed = Vec::new();
    let mut last = 0;
    for (index, invocation) in invocations.iter().enumerate() {
        output.push_str(&text[last..invocation.open]);
        let original = &text[invocation.open..=invocation.close];
        let context = format!("{output}{}", &text[invocation.open..]);
        let shifted = Invocation {
            open: output.len(),
            close: output.len() + (invocation.close - invocation.open),
            group: invocation.group.clone(),
        };
        match format_invocation(&context, &shifted, options) {
            Ok(Some(new)) => {
                output.push_str(&new);
                changed.push(index);
            }
            Ok(None) => output.push_str(original),
            Err(found) => {
                output.push_str(original);
                problems.extend(found.into_iter().map(|(offset, message)| RawProblem {
                    invocation: index,
                    offset,
                    message,
                }));
            }
        }
        last = invocation.close + 1;
    }
    output.push_str(&text[last..]);
    Ok(Pass {
        output,
        problems,
        changed,
        count: invocations.len(),
    })
}

/// A problem as (byte offset after the template's `{`, message).
type Found = Vec<(usize, String)>;

/// Formats one template of `source`. Returns the new text from `{` to `}` if it changes,
/// `None` if it stays, or its problems (it is then left unchanged).
fn format_invocation(
    source: &str,
    invocation: &Invocation,
    options: &Options,
) -> Result<Option<String>, Found> {
    let internal = |check: &str| vec![(0, internal_message(check))];
    let body_start = invocation.open + 1;
    let body = source
        .get(body_start..invocation.close)
        .ok_or_else(|| internal("body offsets"))?;

    // The size is checked first: everything after it (printing tokens, parsing,
    // printing the template) recurses.
    let Size { depth, tokens } = size(invocation.group.stream());
    if depth > MAX_DEPTH {
        return Err(vec![(
            0,
            format!(
                "the template is nested more than {MAX_DEPTH} brackets deep; it is left unchanged"
            ),
        )]);
    }
    if tokens > MAX_TOKENS {
        return Err(vec![(
            0,
            format!(
                "the template is too large (more than {MAX_TOKENS} tokens); it is left unchanged"
            ),
        )]);
    }

    // The body must re-lex to the group's tokens, so the offsets are right.
    let expected = invocation.group.stream().to_string();
    let relexed = body
        .parse::<proc_macro2::TokenStream>()
        .ok()
        .filter(|tokens| tokens.to_string() == expected)
        .ok_or_else(|| internal("body offsets"))?;

    let line_start = source[..invocation.open]
        .rfind('\n')
        .map_or(0, |index| index + 1);
    let line = &source[line_start..];
    let base_indent = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
    if base_indent.contains('\t') || body.split('\n').skip(1).any(starts_with_tab_indent) {
        return Err(vec![(
            0,
            "tab indentation is not supported; the template is left unchanged".to_owned(),
        )]);
    }

    let parsed = match locksley_syntax::parse_str(body) {
        Ok(parsed) => parsed,
        Err(error) => return Err(vec![(1, format!("template does not lex: {error}"))]),
    };
    if !parsed.diagnostics.is_empty() {
        return Err(parsed
            .diagnostics
            .iter()
            .map(|diagnostic| {
                let offset = 1 + diagnostic.span.byte_range().start;
                (offset, diagnostic.message.clone())
            })
            .collect());
    }

    if let Some((offset, c)) = verify::stray_character(body, relexed) {
        return Err(vec![(
            1 + offset,
            format!(
                "U+{:04X} is not whitespace in Rust; the template is left unchanged",
                u32::from(c)
            ),
        )]);
    }

    let after = &source[invocation.close + 1..];
    let rest_of_line = after.find('\n').map_or(after, |end| &after[..end]);
    let cx = layout::Context {
        file: source,
        body_start,
        base_indent,
        open_column: source[line_start..invocation.open].chars().count(),
        rest_of_line: rest_of_line
            .trim_end_matches(comments::is_whitespace)
            .chars()
            .count(),
        multi_line: body.contains('\n'),
        max_width: options.max_width,
    };
    let text =
        layout::template(&parsed.template, &cx).map_err(|unsupported| internal(unsupported.0))?;

    let inner = text
        .strip_prefix('{')
        .and_then(|text| text.strip_suffix('}'))
        .unwrap_or_default();
    verify::check(body, inner).map_err(internal)?;

    let original = &source[invocation.open..=invocation.close];
    Ok((text != original).then_some(text))
}

/// True if a line's leading whitespace holds a tab.
fn starts_with_tab_indent(line: &str) -> bool {
    line.chars()
        .take_while(|c| comments::is_whitespace(*c))
        .any(|c| c == '\t')
}

/// The size of a token stream: its deepest group nesting (1 for a group without groups
/// inside) and its number of token trees (a group counts once, plus its contents).
#[derive(Debug, PartialEq, Eq)]
struct Size {
    depth: usize,
    tokens: usize,
}

fn size(tokens: proc_macro2::TokenStream) -> Size {
    // Iterative, so a pathological template cannot overflow the stack here.
    let mut size = Size {
        depth: 0,
        tokens: 0,
    };
    let mut stack = vec![(tokens.into_iter(), 0usize)];
    while let Some((mut trees, level)) = stack.pop() {
        if let Some(tree) = trees.next() {
            stack.push((trees, level));
            size.tokens += 1;
            if let proc_macro2::TokenTree::Group(group) = tree {
                size.depth = size.depth.max(level + 1);
                stack.push((group.stream().into_iter(), level + 1));
            }
        }
    }
    size
}

/// The error for a `source` that does not lex. `proc-macro2` gives a position but no reason;
/// for a reserved prefix the message adds it.
fn lex_error(error: proc_macro2::LexError, source: &str) -> FileError {
    let start = error.span().start();
    // A span without a position reports line 0.
    let known = start.line > 0;
    let rest = source
        .get(error.span().byte_range().start..)
        .filter(|_| known)
        .unwrap_or_default();
    FileError::Lex {
        line: known.then_some(start.line),
        column: known.then_some(start.column + 1),
        message: match joins::reserved_prefix(rest) {
            Some((name, next)) => {
                let or = if next == '\'' {
                    "write strings in double quotes"
                } else {
                    "close the string before it"
                };
                format!(
                    "`{name}{next}` is read as a reserved prefix (Rust 2021): \
                     write a space before `{next}`, or {or}"
                )
            }
            None => error.to_string(),
        },
    }
}

fn internal_message(check: &str) -> String {
    format!("internal formatter error: {check}; the template is left unchanged")
}

/// 1-based line and column (in chars) of a byte offset.
fn position(source: &str, offset: usize) -> (usize, usize) {
    let before = source.get(..offset).unwrap_or(source);
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |index| index + 1);
    (line, before[line_start..].chars().count() + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_counts_depth_and_tokens() {
        let flat = size("a b".parse().expect("lexes"));
        assert_eq!(
            flat,
            Size {
                depth: 0,
                tokens: 2
            }
        );
        let nested = size("p { a (b [c]) } d {}".parse().expect("lexes"));
        assert_eq!(
            nested,
            Size {
                depth: 3,
                tokens: 9
            }
        );
    }
}
