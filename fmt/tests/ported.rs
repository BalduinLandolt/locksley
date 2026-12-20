//! Formats the ported runtime tests (`locksley/tests/*.rs` and
//! `locksley/tests/compile_fail/*.rs`) and the book's Rust blocks in memory: idempotent,
//! no internal formatter errors, and every template with a syntax error is reported and
//! left byte for byte unchanged. Nothing is written.

use std::{
    fs,
    path::{Path, PathBuf},
};

use locksley_fmt::{Options, format_file};
use proc_macro2::{Delimiter, TokenStream, TokenTree};

#[expect(dead_code, reason = "only the book's blocks are used here")]
#[path = "../../syntax/tests/support/bodies.rs"]
mod bodies;

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
        .map(|entry| entry.expect("readable directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect();
    files.sort();
    files
}

/// The text (`{` to `}`) of every brace-delimited `html!`/`html_lazy!` group that is not
/// inside another one or a `macro_rules!` body.
fn templates(tokens: TokenStream, source: &str, found: &mut Vec<String>) {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    for (index, tree) in trees.iter().enumerate() {
        let TokenTree::Group(group) = tree else {
            continue;
        };
        let after_bang = index >= 2
            && matches!(&trees[index - 1], TokenTree::Punct(punct) if punct.as_char() == '!');
        let is_template = after_bang
            && group.delimiter() == Delimiter::Brace
            && matches!(&trees[index - 2], TokenTree::Ident(ident) if ident == "html" || ident == "html_lazy");
        let is_macro_rules = index >= 3
            && matches!(&trees[index - 3], TokenTree::Ident(ident) if ident == "macro_rules");
        if is_template {
            let start = group.span_open().byte_range().start;
            let end = group.span_close().byte_range().end;
            found.push(source[start..end].to_owned());
        } else if !is_macro_rules {
            templates(group.stream(), source, found);
        }
    }
}

/// Formats `source` twice and checks the result; returns the number of templates, and of
/// templates with a syntax error.
fn check_formatting(name: &str, source: &str) -> (usize, usize) {
    let options = Options::default();
    let formatted = format_file(source, &options).unwrap_or_else(|error| panic!("{name}: {error}"));
    for problem in &formatted.problems {
        assert!(
            !problem.message.contains("internal formatter error"),
            "{name}:{problem}"
        );
    }

    let again = format_file(&formatted.output, &options)
        .unwrap_or_else(|error| panic!("{name} (second run): {error}"));
    assert_eq!(again.output, formatted.output, "{name}: not idempotent");

    let mut found = Vec::new();
    templates(source.parse().expect("sources lex"), source, &mut found);
    let count = found.len();
    let mut broken = 0;
    for template in found {
        let body = &template[1..template.len() - 1];
        let parsed = locksley_syntax::parse_str(body).expect("bodies lex");
        if !parsed.diagnostics.is_empty() {
            broken += 1;
            assert!(
                formatted.output.contains(&template),
                "{name}: a broken template changed:\n{template}"
            );
        }
    }
    assert_eq!(
        broken == 0,
        formatted.problems.is_empty(),
        "{name}: problems {:?} for {broken} broken templates",
        formatted.problems
    );
    (count, broken)
}

#[test]
fn ported_tests_format_safely() {
    let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../locksley/tests");
    let mut files = rust_files(&tests);
    let compile_fail = rust_files(&tests.join("compile_fail"));
    assert!(compile_fail.len() >= 10, "compile-fail tests missing");
    files.extend(compile_fail);

    let mut broken_templates = 0;
    for path in files {
        let source = fs::read_to_string(&path).expect("test files are UTF-8");
        broken_templates += check_formatting(&path.display().to_string(), &source).1;
    }
    assert!(
        broken_templates >= 10,
        "only {broken_templates} broken templates"
    );
}

#[test]
fn book_blocks_format_safely() {
    let mut count = 0;
    for (name, source) in bodies::book_rust_blocks() {
        count += check_formatting(&name, &source).0;
    }
    assert!(count >= 25, "only {count} templates in the book");
}
