//! The JSDoc block before an exported function: its first paragraph, `@param` and
//! `@returns` (`@return`). Other tags are ignored.

use oxc_ast::Comment;
use oxc_span::Span;

use crate::Diagnostic;
use crate::analyze::{Kind, Source};

/// A JSDoc block, parsed.
#[derive(Debug)]
pub(crate) struct Doc {
    /// The first paragraph of the description, as one line of plain text: no line
    /// breaks or control characters, and no leading code fence ([`summary`]).
    pub(crate) summary: String,
    params: Vec<Tag>,
    returns: Option<Tag>,
    /// Malformed tags.
    errors: Vec<(u32, String, &'static str)>,
}

/// `@param {type} name` or `@returns {type}`, with the tag's byte offset.
#[derive(Debug)]
struct Tag {
    offset: u32,
    ty: Option<String>,
    name: String,
}

/// The JSDoc block (`/** .. */`) before `start`. Only whitespace and other comments
/// (`// ..`, `/* .. */`, such as a lint directive) may stand between; they are skipped.
pub(crate) fn before(source: &Source<'_>, comments: &[Comment], start: u32) -> Option<Doc> {
    let mut start = start;
    for comment in comments.iter().rev() {
        if comment.span.end > start {
            continue;
        }
        let between = &source.text[comment.span.end as usize..start as usize];
        if !between.trim().is_empty() {
            return None;
        }
        if let Some((text, offset)) = jsdoc_text(source, comment) {
            return Some(parse(text, offset));
        }
        start = comment.span.start;
    }
    None
}

/// The text of a JSDoc comment after `/**`, with its byte offset; `None` for any other
/// comment.
fn jsdoc_text<'s>(source: &Source<'s>, comment: &Comment) -> Option<(&'s str, u32)> {
    if !comment.is_block() {
        return None;
    }
    let content = comment.content_span();
    let text = &source.text[content.start as usize..content.end as usize];
    // `/**` then content: the content span starts after `/*`.
    let text = text.strip_prefix('*')?;
    if text.starts_with('*') {
        // `/***` is not JSDoc.
        return None;
    }
    Some((text, content.start + 1))
}

fn parse(text: &str, mut offset: u32) -> Doc {
    let mut doc = Doc {
        summary: String::new(),
        params: Vec::new(),
        returns: None,
        errors: Vec::new(),
    };
    let mut description = Vec::new();
    let mut in_tags = false;
    for raw in text.split('\n') {
        let line_offset = offset;
        offset += u32::try_from(raw.len() + 1).unwrap_or(u32::MAX);
        let trimmed = raw.trim_start();
        let mut skipped = raw.len() - trimmed.len();
        let line = match trimmed.strip_prefix('*') {
            Some(rest) => {
                skipped += 1;
                rest
            }
            None => trimmed,
        };
        let line = match line.strip_prefix(' ') {
            Some(rest) => {
                skipped += 1;
                rest
            }
            None => line,
        };
        let line = line.trim_end();
        let at = line_offset + u32::try_from(skipped).unwrap_or(0);
        if line.starts_with('@') {
            in_tags = true;
            tag(&mut doc, line, at);
        } else if !in_tags {
            description.push(line.to_owned());
        }
    }
    let paragraph: Vec<String> = description
        .into_iter()
        .skip_while(|line| line.is_empty())
        .take_while(|line| !line.is_empty())
        .collect();
    doc.summary = summary(&paragraph);
    doc
}

/// The paragraph as one line of the stub's doc comment. One line keeps the JSDoc's
/// Markdown from becoming Rust doc structure: no code fence that would run as a
/// doctest, no list continuation for clippy's `doc_lazy_continuation`, no indented
/// code block; a bare `\r` (a rustc error in a doc comment) and other control
/// characters become spaces. Every run of three or more backticks or tildes (a fence
/// anywhere) and a leading block marker (`-`, `*`, `+`, `>`, `#`, `1.`, `1)`: a list,
/// quote or heading, which a reference definition or fence could follow) are escaped
/// with backslashes, so the line stays one plain paragraph.
fn summary(paragraph: &[String]) -> String {
    let text: String = paragraph
        .iter()
        .map(|line| line.trim())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut text = escape_fences(&text);
    if text.starts_with(['-', '*', '+', '>', '#']) {
        text.insert(0, '\\');
    } else {
        let digits = text.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && text[digits..].starts_with(['.', ')']) {
            text.insert(digits, '\\');
        }
    }
    text
}

/// Escapes each character of a run of three or more backticks or tildes.
fn escape_fences(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        let run = chars[index..].iter().take_while(|&&d| d == c).count();
        if (c == '`' || c == '~') && run >= 3 {
            for _ in 0..run {
                out.push('\\');
                out.push(c);
            }
        } else {
            out.extend(std::iter::repeat_n(c, run));
        }
        index += run;
    }
    out
}

/// One tag line.
fn tag(doc: &mut Doc, line: &str, offset: u32) {
    let name_end = line[1..]
        .find(|c: char| !c.is_ascii_alphabetic())
        .map_or(line.len(), |index| index + 1);
    let tag_name = &line[1..name_end];
    let rest = line[name_end..].trim_start();
    let (ty, rest) = match rest.strip_prefix('{') {
        Some(after) => {
            let mut depth = 1;
            let mut end = None;
            for (index, c) in after.char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(index);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else {
                doc.errors.push((
                    offset,
                    format!("`@{tag_name}` has a `{{` without `}}`"),
                    "write the type in braces: `@param {number} x`",
                ));
                return;
            };
            (
                Some(after[..end].trim().to_owned()),
                after[end + 1..].trim_start(),
            )
        }
        None => (None, rest),
    };
    let word = rest.split_whitespace().next().unwrap_or("");
    match tag_name {
        "param" | "arg" | "argument" => {
            if word.is_empty() {
                doc.errors.push((
                    offset,
                    format!("`@{tag_name}` names no parameter"),
                    "write `@param {number} x`",
                ));
            } else if ty.is_none() && rest[word.len()..].trim_start().starts_with('{') {
                doc.errors.push((
                    offset,
                    format!("`@{tag_name} {word} {{..}}` has the type after the name"),
                    "write the type first: `@param {number} x`",
                ));
            } else if word.starts_with('[') {
                doc.errors.push((
                    offset,
                    format!("`@{tag_name} {word}` declares an optional parameter"),
                    "a `js!` call passes every argument: drop the brackets",
                ));
            } else {
                doc.params.push(Tag {
                    offset,
                    ty,
                    name: word.to_owned(),
                });
            }
        }
        "returns" | "return" => {
            if doc.returns.is_some() {
                doc.errors.push((
                    offset,
                    "a second `@returns`".to_owned(),
                    "keep one `@returns {type}`",
                ));
            } else {
                doc.returns = Some(Tag {
                    offset,
                    ty,
                    name: String::new(),
                });
            }
        }
        _ => {}
    }
}

/// A value type: `number`, `string`, `boolean`, or `*`/`any`.
fn value_kind(ty: &str) -> Option<Kind> {
    match ty {
        "number" => Some(Kind::Num),
        "string" => Some(Kind::Str),
        "boolean" => Some(Kind::Bool),
        "*" | "any" => Some(Kind::Any),
        _ => None,
    }
}

/// The parameter kinds (one per argument) and the return kind.
pub(crate) fn kinds(
    source: &Source<'_>,
    name: &str,
    doc: Option<&Doc>,
    args: &[(String, Span)],
    returns_value: bool,
    diagnostics: &mut Vec<Diagnostic>,
) -> (Vec<Kind>, Kind) {
    let mut params = vec![Kind::Any; args.len()];
    let Some(doc) = doc else {
        return (
            params,
            if returns_value {
                Kind::Any
            } else {
                Kind::Stmts
            },
        );
    };
    for (offset, message, help) in &doc.errors {
        diagnostics.push(source.error(*offset, message.clone()).help(*help));
    }
    let mut documented = vec![false; args.len()];
    for tag in &doc.params {
        let Some(index) = args.iter().position(|(arg, _)| *arg == tag.name) else {
            let names: Vec<String> = args.iter().map(|(arg, _)| format!("`{arg}`")).collect();
            let help = if names.is_empty() {
                format!("`{name}` takes no arguments (the context parameter needs no `@param`)")
            } else {
                format!(
                    "the arguments of `{name}` are {} (the context parameter needs no `@param`)",
                    names.join(", ")
                )
            };
            diagnostics.push(
                source
                    .error(
                        tag.offset,
                        format!("`@param {}` names no parameter of `{name}`", tag.name),
                    )
                    .help(help),
            );
            continue;
        };
        if documented[index] {
            diagnostics
                .push(source.error(tag.offset, format!("`@param {}` appears twice", tag.name)));
            continue;
        }
        documented[index] = true;
        if let Some(ty) = &tag.ty {
            match value_kind(ty) {
                Some(kind) => params[index] = kind,
                None => diagnostics.push(
                    source
                        .error(tag.offset, format!("unknown JSDoc type `{{{ty}}}` for `{}`", tag.name))
                        .help("a parameter is `{number}`, `{string}`, `{boolean}` or `{*}` (any value)"),
                ),
            }
        }
    }

    let returns = match &doc.returns {
        None => {
            if returns_value {
                Kind::Any
            } else {
                Kind::Stmts
            }
        }
        Some(tag) => match tag.ty.as_deref() {
            None => {
                diagnostics.push(source.error(tag.offset, "`@returns` without a type").help(
                    "write `@returns {string}` (or `{number}`, `{boolean}`, `{*}`, `{void}`)",
                ));
                Kind::Any
            }
            Some("void" | "undefined") => {
                if returns_value {
                    diagnostics.push(
                        source
                            .error(
                                tag.offset,
                                format!(
                                    "`{name}` returns a value but declares `@returns {{void}}`"
                                ),
                            )
                            .help("declare the value's type, or drop the `return <value>`"),
                    );
                }
                Kind::Stmts
            }
            Some(ty) => match value_kind(ty) {
                Some(kind) => {
                    if !returns_value {
                        diagnostics.push(
                            source
                                .error(tag.offset, format!("`{name}` declares `@returns {{{ty}}}` but never returns a value"))
                                .help("return the value, or write `@returns {void}`"),
                        );
                    }
                    kind
                }
                None => {
                    diagnostics.push(
                        source
                            .error(tag.offset, format!("unknown JSDoc type `{{{ty}}}` in `@returns`"))
                            .help("a return type is `{number}`, `{string}`, `{boolean}`, `{*}` (any value) or `{void}`"),
                    );
                    Kind::Any
                }
            },
        },
    };
    (params, returns)
}
