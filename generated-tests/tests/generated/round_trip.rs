//! Parsing and printing, and formatting, keep a template.

use locksley_fmt::{Options, format_file};
use locksley_syntax::{Parsed, ast::Markup, parse_str, parse_tokens, print};
use proc_macro2::{TokenStream, TokenTree};
use proptest::{prelude::*, test_runner::TestCaseResult};

use crate::templates::{self, Gaps};

fn parse(source: &str) -> Result<Parsed, TestCaseError> {
    parse_str(source).map_err(|error| TestCaseError::fail(format!("{source:?}: {error}")))
}

fn lex(source: &str) -> Result<TokenStream, TestCaseError> {
    source
        .parse()
        .map_err(|error| TestCaseError::fail(format!("{source:?}: {error}")))
}

/// The tokens one by one, without spacing and spans.
fn flat(tokens: TokenStream) -> Vec<String> {
    let mut texts = Vec::new();
    for tree in tokens {
        match tree {
            TokenTree::Group(group) => {
                texts.push(format!("{:?}", group.delimiter()));
                texts.extend(flat(group.stream()));
                texts.push("end".to_owned());
            }
            // A tuple index of an index, `x.1.5`, lexes as a float and parses as two numbers.
            TokenTree::Literal(literal) if is_float(&literal.to_string()) => {
                let literal = literal.to_string();
                let (whole, fraction) = literal.split_once('.').unwrap_or_default();
                texts.extend([whole, ".", fraction].map(str::to_owned));
            }
            tree => texts.push(tree.to_string()),
        }
    }
    texts
}

fn is_float(literal: &str) -> bool {
    literal.contains('.') && literal.chars().all(|c| c == '.' || c.is_ascii_digit())
}

/// Checks that printing gives the source back, and that the tree holds every token. The
/// second does not follow from the first: a token missing from the tree would be printed
/// with the whitespace before the next one.
fn prints_back(source: &str) -> TestCaseResult {
    prop_assert_eq!(print(&parse(source)?.template), source);
    let tokens = lex(source)?;
    let parsed = parse_tokens(tokens.clone());
    let printed = print(&parsed.template);
    prop_assert_eq!(flat(lex(&printed)?), flat(tokens));
    Ok(())
}

/// The template's tree without whitespace, comments and positions.
fn tree(source: &str) -> Result<String, TestCaseError> {
    Ok(without_spans(&parse_tokens(lex(source)?).template))
}

/// The debug output of a tree without positions.
fn without_spans(tree: &impl std::fmt::Debug) -> String {
    let tree = format!("{tree:?}");
    // `proc-macro2` shows a span as `bytes(1..2)`.
    let mut parts = tree.split("bytes(");
    let mut bare = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        bare.push_str(part.split_once(')').map_or(part, |(_, rest)| rest));
    }
    bare
}

/// The text between the braces of the only template in a file made by [`file`].
fn body(file: &str) -> &str {
    let start = file.find('{').map_or(0, |open| open + 1);
    &file[start..file.rfind('}').unwrap_or(file.len())]
}

fn file(template: &str) -> String {
    format!("html! {{{template}}}\n")
}

/// `source` without Rust's whitespace (`Pattern_White_Space`), which has the direction marks.
fn without_whitespace(source: &str) -> String {
    source
        .chars()
        .filter(|c| {
            !matches!(
                c,
                '\t'..='\r' | ' ' | '\u{85}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}'
            )
        })
        .collect()
}

/// How many lines end with each line comment: fewer when one comment takes in the next.
fn line_comments(source: &str) -> Vec<usize> {
    let count = |comment: &&str| {
        source
            .lines()
            .filter(|line| line.trim_end().ends_with(comment))
            .count()
    };
    templates::LINE_COMMENTS.iter().map(count).collect()
}

/// Checks that the file formats without a problem (a failed self-check of the formatter is
/// one), that formatting again changes nothing, and that only whitespace changes and the
/// tree stays.
fn formats(template: &str, max_width: usize) -> TestCaseResult {
    let options = Options { max_width };
    let source = file(template);
    let format = |source: &str| {
        format_file(source, &options).map_err(|error| TestCaseError::fail(error.to_string()))
    };
    let formatted = format(&source)?;
    prop_assert!(
        formatted.problems.is_empty(),
        "{:?}\n{}",
        formatted.problems,
        source
    );
    let again = format(&formatted.output)?;
    prop_assert_eq!(&again.output, &formatted.output, "not idempotent");
    prop_assert_eq!(
        without_whitespace(&formatted.output),
        without_whitespace(&source)
    );
    prop_assert_eq!(line_comments(&formatted.output), line_comments(&source));
    prop_assert_eq!(tree(body(&formatted.output))?, tree(template)?);
    Ok(())
}

proptest! {
    #![proptest_config(crate::config())]

    #[test]
    fn valid_templates_print_back(source in templates::valid(Gaps::All)) {
        let diagnostics = parse(&source)?.diagnostics;
        prop_assert!(diagnostics.is_empty(), "{:?}", diagnostics);
        prints_back(&source)?;
    }

    #[test]
    fn broken_templates_print_back(source in templates::broken()) {
        prints_back(&source)?;
    }

    #[test]
    fn any_tokens_print_back(source in templates::tokens()) {
        prints_back(&source)?;
    }

    /// Only the markup with the leftover tokens is lost, with one error.
    #[test]
    fn leftover_tokens_stay_local([before, failed, after] in templates::leftovers()) {
        let source = format!("{before}\n{failed}\n{after}");
        prints_back(&source)?;
        let markups = |source: &str| -> Result<_, TestCaseError> {
            Ok(parse_tokens(lex(source)?).template.markups.markups)
        };
        let [before, after] = [markups(&before)?, markups(&after)?];
        let parsed = parse_tokens(lex(&source)?);
        let messages: Vec<_> = parsed.diagnostics.iter().map(|d| &d.message).collect();
        prop_assert!(
            matches!(&messages[..], [message] if message.starts_with("unexpected token")),
            "{:?} for {}",
            messages,
            source
        );
        let found = parsed.template.markups.markups;
        prop_assert_eq!(found.len(), before.len() + 1 + after.len(), "{}", source);
        let (start, rest) = found.split_at(before.len());
        prop_assert!(matches!(rest[0], Markup::Error(_)), "{}", source);
        prop_assert_eq!(without_spans(&start), without_spans(&&before[..]));
        prop_assert_eq!(without_spans(&&rest[1..]), without_spans(&&after[..]));
    }

    #[test]
    fn formatting_keeps_the_template(
        source in templates::valid(Gaps::Formatter),
        max_width in 20_usize..120,
    ) {
        formats(&source, max_width)?;
    }

    #[test]
    fn characters_that_are_no_whitespace_are_reported(source in templates::not_whitespace()) {
        let source = file(&source);
        let formatted = format_file(&source, &Options::default())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(&formatted.output, &source);
        let (before, _) = source
            .split_once(['\u{a0}', '\u{3000}'])
            .expect("a character that is no whitespace");
        let line = before.matches('\n').count() + 1;
        let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
        let [problem] = &formatted.problems[..] else {
            return Err(TestCaseError::fail(format!("{:?}", formatted.problems)));
        };
        prop_assert!(problem.message.contains("is not whitespace in Rust"), "{}", problem.message);
        prop_assert_eq!((problem.line, problem.column), (line, column));
    }
}
