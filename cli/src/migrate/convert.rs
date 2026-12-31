//! Converting one template of Maud's in the text of its file.
//!
//! While the fixes run, the calls that are converted are written `maud::html!`, so the search
//! tells them from templates of Locksley's nested in them, which stay as they are.

use std::{collections::HashMap, ops::Range};

use locksley_fmt::{FileError, Options, Problem, format_changed};
use locksley_syntax::{
    ast::{Attribute, HtmlNamePunct},
    check::CheckOptions,
    find::{self, Library, Obstacle},
    parse_str,
};
use proc_macro2::Delimiter;

use super::{
    differences::{glued_words, quoted_names},
    order::{Head, heads},
};
use crate::{
    analyze::{Found, Reading, analyze_call, on_large_stack},
    calls::{Call, subtree, templates},
    elements,
    fix::{MAX_STEPS, apply},
};

pub(crate) struct Settings<'s> {
    pub(crate) options: CheckOptions,
    /// Whether the fix of a finding is wanted: its lint is not allowed.
    pub(crate) reported: &'s (dyn Fn(&Found) -> bool + Sync),
}

pub(crate) enum Outcome {
    Converted(Converted),
    Refused(Refusal),
}

pub(crate) struct Refusal {
    /// The offset of the call in the file as it was.
    pub(crate) call: usize,
    /// The offset there of what is in the way.
    pub(crate) offset: usize,
    pub(crate) reason: String,
}

pub(crate) struct Converted {
    /// The converted call, not formatted.
    pub(crate) text: String,
    /// For the template and each one nested in it, in source order, whether it was converted.
    pub(crate) converted: Vec<bool>,
    /// The classes that Locksley would have read as a part of an attribute name, with it.
    pub(crate) dotted: Vec<Dotted>,
    /// The words glued to a string, which Maud drops.
    pub(crate) glued: Vec<String>,
    /// How often each quoted name was there before.
    pub(crate) quoted: HashMap<String, usize>,
    /// The heads of its elements before.
    pub(crate) heads: Vec<Head>,
}

/// `.card` in `data-indicator:busy .card`.
pub(crate) struct Dotted {
    pub(crate) attribute: String,
    pub(crate) class: String,
}

/// The template as it was read, its calls marked.
struct Prepared {
    text: String,
    dotted: Vec<Dotted>,
    glued: Vec<String>,
    quoted: HashMap<String, usize>,
    heads: Vec<Head>,
}

/// Converts the template at `call` in `source`. `bodies` are those of the functions and templates
/// of the file, in source order. Unrelated ones say nothing about this template and are left out,
/// since the text is read again after every step.
pub(crate) fn convert(
    source: &str,
    call: Range<usize>,
    bodies: &[Range<usize>],
    settings: &Settings<'_>,
) -> Result<Outcome, FileError> {
    let (text, start) = excerpt(source, &call, bodies);
    let mut outcome = convert_in(&text, start, settings)?;
    if let Outcome::Refused(refusal) = &mut outcome {
        refusal.call = refusal.call - start + call.start;
        refusal.offset = refusal.offset - start + call.start;
    }
    Ok(outcome)
}

/// `source` without those `bodies` that neither hold `call` nor are in it, and where that starts.
fn excerpt(source: &str, call: &Range<usize>, bodies: &[Range<usize>]) -> (String, usize) {
    let mut text = String::new();
    let mut start = call.start;
    let mut copied = 0;
    for body in bodies {
        // One in a body that is left out is gone with it.
        if body.start >= copied && (body.end <= call.start || body.start >= call.end) {
            text.push_str(&source[copied..body.start]);
            copied = body.end;
            if body.end <= call.start {
                start -= body.len();
            }
        }
    }
    text.push_str(&source[copied..]);
    (text, start)
}

fn convert_in(source: &str, start: usize, settings: &Settings<'_>) -> Result<Outcome, FileError> {
    let prepared = on_large_stack(|| prepare(source, start))?;
    let Prepared {
        mut text,
        dotted,
        glued,
        quoted,
        heads,
    } = match prepared {
        Ok(prepared) => prepared,
        Err(refusal) => return Ok(Outcome::Refused(refusal)),
    };

    // Read as Maud's, until every class stands before the attributes.
    text = fix_all(text, start, Reading::Maud, settings)?;
    if let Some(left) = on_large_stack(|| dotted_names(&text, start))?.first() {
        return Ok(Outcome::Refused(Refusal {
            call: start,
            offset: start,
            reason: format!(
                "`.{}` after `{}` is a class in Maud and a part of the attribute's name in \
                 Locksley, and an error in the element keeps it from being moved: write it \
                 before the attributes",
                left.class, left.attribute
            ),
        }));
    }

    text = fix_all(text, start, Reading::Locksley, settings)?;
    let (written, converted) = on_large_stack(|| written(&text, start))?;
    Ok(Outcome::Converted(Converted {
        text: only_the_call(source, &written, start)?,
        converted,
        dotted,
        glued,
        quoted,
        heads,
    }))
}

/// The call at `start` in `text`, which is `source` with that call converted.
fn only_the_call(source: &str, text: &str, start: usize) -> Result<String, FileError> {
    on_large_stack(|| {
        let end = |text| Ok(subtree(text, start)?[0].end());
        let (old, new) = (end(source)?, end(text)?);
        if source[..start] != text[..start] || source[old..] != text[new..] {
            return Err(FileError::Internal(
                "the text around a template changed".into(),
            ));
        }
        Ok(text[start..new].to_owned())
    })
}

fn prepare(source: &str, start: usize) -> Result<Result<Prepared, Refusal>, FileError> {
    let all = templates(source)?;
    let Some(root) = all.iter().position(|call| call.start() == start) else {
        return Err(FileError::Internal("a template is gone".into()));
    };
    let mut converts = vec![false; all.len()];
    let mut edits = Vec::new();
    for (index, call) in all.iter().enumerate().skip(root) {
        if call.start() >= all[root].end() {
            break;
        }
        // What is not visible is Maud's in a template of Maud's.
        converts[index] = index == root
            || match call.invocation.library {
                Library::Maud => true,
                Library::Locksley => false,
                Library::Unknown => call.parent.is_some_and(|parent| converts[parent]),
            };
        if !converts[index] {
            continue;
        }
        let refused = obstacle(source, call)
            .map(|reason| (call.start(), reason))
            .or_else(|| parse_error(source, call));
        if let Some((offset, reason)) = refused {
            return Ok(Err(Refusal {
                call: call.start(),
                offset,
                reason,
            }));
        }
        let path = &source[call.start()..call.name()];
        if call.invocation.library != Library::Maud || path.is_empty() {
            edits.push((call.start()..call.name(), "maud::"));
        }
    }
    let mut text = source.to_owned();
    for (range, path) in edits.into_iter().rev() {
        text.replace_range(range, path);
    }

    let mut glued = Vec::new();
    let mut quoted = HashMap::new();
    let calls = subtree(&text, start)?;
    let heads = heads(&text, &calls);
    for call in calls {
        if call.invocation.library == Library::Maud
            && let Ok(parsed) = call.parse(&text)
        {
            glued.extend(glued_words(&parsed.template));
            for (name, _) in quoted_names(&parsed.template) {
                *quoted.entry(name).or_default() += 1;
            }
        }
    }
    let dotted = dotted_names(&text, start)?;
    Ok(Ok(Prepared {
        text,
        dotted,
        glued,
        quoted,
        heads,
    }))
}

/// Why `call` cannot be converted, whatever is in it.
pub(crate) fn obstacle(source: &str, call: &Call) -> Option<String> {
    let invocation = &call.invocation;
    let name = source[call.name()..call.open()].trim_end();
    match invocation.obstacle {
        Some(Obstacle::Renamed) => {
            return Some(format!(
                "`{name}` is a macro of Maud's under another name: call it as `html!`"
            ));
        }
        Some(Obstacle::MacroRules) if invocation.library == Library::Maud => {
            return Some(
                "it is in the body of a `macro_rules!`, and only where that is used is it known \
                 what the template is: convert it by hand"
                    .to_owned(),
            );
        }
        Some(Obstacle::MacroRules) => {
            return Some(
                "it is in the body of a `macro_rules!`, and where that is used decides whose \
                 `html!` this is: convert it by hand"
                    .to_owned(),
            );
        }
        None => {}
    }
    if source[call.start()..call.name()].contains('/') {
        return Some("a comment stands in the macro's path: move it".to_owned());
    }
    if invocation.group.delimiter() != Delimiter::Brace {
        return Some(format!("write it with braces: `{name} {{ .. }}`"));
    }
    invocation
        .oversized()
        .map(|reason| format!("the template {reason}"))
}

/// The first error of the parser in `call`, with its offset.
fn parse_error(source: &str, call: &Call) -> Option<(usize, String)> {
    let body = call.open() + 1;
    match call.parse(source) {
        Ok(parsed) => parsed.diagnostics.first().map(|error| {
            (
                body + error.span.byte_range().start,
                format!("the template does not parse: {}", error.message),
            )
        }),
        Err(error) => Some((
            body + error.span().byte_range().start,
            format!("the template does not lex: {error}"),
        )),
    }
}

/// The names in the marked calls that Locksley reads on after a `.`, where Maud ends them.
fn dotted_names(text: &str, start: usize) -> Result<Vec<Dotted>, FileError> {
    let mut dotted = Vec::new();
    for call in subtree(text, start)? {
        if call.invocation.library != Library::Maud {
            continue;
        }
        let Ok(parsed) = parse_str(&text[call.open() + 1..call.end() - 1]) else {
            continue;
        };
        elements::walk(&parsed.template.markups, (), &mut |element, ()| {
            for attribute in &element.attrs {
                let Attribute::Named { name, .. } = attribute else {
                    continue;
                };
                let dot =
                    |punct: Option<&HtmlNamePunct>| matches!(punct, Some(HtmlNamePunct::Dot(_)));
                if name.name.pairs().any(|pair| dot(pair.punct().copied()))
                    && let Some((attribute, class)) = name.to_string().split_once('.')
                {
                    dotted.push(Dotted {
                        attribute: attribute.to_owned(),
                        class: class.to_owned(),
                    });
                }
            }
        });
    }
    Ok(dotted)
}

/// Applies the fixes in the template at `start` until none is left.
fn fix_all(
    mut text: String,
    start: usize,
    reading: Reading,
    settings: &Settings<'_>,
) -> Result<String, FileError> {
    let analyze = |text: &str| analyze_call(text, settings.options, start, reading);
    let mut found = analyze(&text)?;
    for _ in 0..MAX_STEPS {
        let Some(step) = apply(&text, &found, settings.reported, analyze)? else {
            return Ok(text);
        };
        text = step.source;
        found = step.found;
    }
    Err(FileError::Internal("the fixes do not settle".into()))
}

/// The text with the marked calls written as Locksley's, and which calls those are.
fn written(text: &str, start: usize) -> Result<(String, Vec<bool>), FileError> {
    let calls = subtree(text, start)?;
    let mut new = text.to_owned();
    for call in calls.iter().rev() {
        if call.invocation.library == Library::Maud {
            let absolute = text[call.start()..].starts_with("::");
            let path = if absolute {
                "::locksley::"
            } else {
                "locksley::"
            };
            new.replace_range(call.start()..call.name(), path);
        }
    }
    let converted = calls
        .iter()
        .map(|call| call.invocation.library == Library::Maud)
        .collect();
    Ok((new, converted))
}

/// Formats the templates at `starts`, which are in source order. The problems have places in
/// `text`. A template nested in another one is Rust code there, which the formatter leaves alone.
pub(crate) fn format(
    text: &str,
    starts: &[usize],
    options: &Options,
) -> Result<(String, Vec<Problem>), FileError> {
    let ends: Vec<usize> = on_large_stack(|| {
        let found = find::find(text).map_err(|error| FileError::lex(&error, text))?;
        let calls = found.iter().filter(|call| starts.contains(&call.start));
        Ok(calls.map(|call| call.close).collect())
    })?;
    if ends.is_empty() {
        return Ok((text.to_owned(), Vec::new()));
    }
    // Only these templates differ from `before`, so only these are formatted.
    let mut before = text.to_owned();
    for end in ends.into_iter().rev() {
        before.insert(end, ' ');
    }
    let formatted = format_changed(text, &before, options)?;
    Ok((formatted.output, formatted.problems))
}
