//! Template sources shared by the round-trip, check and trivia tests: the hand-written
//! corpus, every `html!` / `html_lazy!` body in the ported runtime tests, and the
//! formatter corpus's examples.

use std::{
    fs,
    path::{Path, PathBuf},
};

use proc_macro2::{TokenStream, TokenTree};

/// The corpus files (`tests/corpus/*.txt`) as `(file name, source)`, sorted.
pub fn corpus() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut files: Vec<(String, String)> = fs::read_dir(&dir)
        .expect("the corpus directory exists")
        .map(|entry| {
            let path = entry.expect("corpus entries are readable").path();
            let name = path
                .file_name()
                .expect("corpus entries have file names")
                .to_string_lossy()
                .into_owned();
            let source = fs::read_to_string(&path).expect("corpus files are UTF-8");
            (name, source)
        })
        .collect();
    files.sort();
    assert!(files.len() >= 8, "corpus incomplete: {files:?}");
    files
}

/// The `.rs` files directly in `dir`, sorted.
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
        .map(|entry| entry.expect("directory entries are readable").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect();
    files.sort();
    files
}

/// Collects the inner source text of every `html! { .. }` and `html_lazy! { .. }` group
/// (any delimiter) in `tokens`, recursively, including bodies nested in other bodies and
/// in `macro_rules!`.
fn collect_bodies(tokens: TokenStream, source: &str, bodies: &mut Vec<String>) {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    for (index, tree) in trees.iter().enumerate() {
        if let TokenTree::Group(group) = tree {
            let is_body = index >= 2
                && matches!(&trees[index - 1], TokenTree::Punct(punct) if punct.as_char() == '!')
                && matches!(&trees[index - 2], TokenTree::Ident(ident) if ident == "html" || ident == "html_lazy");
            if is_body {
                let start = group.span_open().byte_range().end;
                let end = group.span_close().byte_range().start;
                let body = &source[start..end];
                // Guards the offsets: the slice holds exactly the group's tokens.
                let relexed: TokenStream = body.parse().expect("a group body lexes");
                assert_eq!(relexed.to_string(), group.stream().to_string());
                bodies.push(body.to_owned());
            }
            collect_bodies(group.stream(), source, bodies);
        }
    }
}

/// Every template body in `locksley/tests/*.rs`, `locksley/tests/compile_fail/*.rs`
/// and `locksley/tests/compile_fail_datastar/*.rs`, as `(name, body)`.
pub fn ported_test_bodies() -> Vec<(String, String)> {
    let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../locksley/tests");
    let mut files = rust_files(&tests);
    files.extend(rust_files(&tests.join("compile_fail")));
    files.extend(rust_files(&tests.join("compile_fail_datastar")));
    assert!(files.len() >= 15, "ported tests missing: {files:?}");

    let all = bodies_of(files);
    assert!(all.len() >= 100, "only {} template bodies found", all.len());
    all
}

/// Every template body in the formatter corpus's examples
/// (`fmt/tests/corpus/examples/*.rs`), as `(name, body)`.
#[allow(
    dead_code,
    reason = "only `tests/check.rs` of the including crates uses it"
)]
pub fn corpus_views() -> Vec<(String, String)> {
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fmt/tests/corpus/examples");
    let files = rust_files(&examples);
    assert!(files.len() >= 10, "corpus examples missing: {files:?}");

    let all = bodies_of(files);
    assert!(all.len() >= 100, "only {} example bodies found", all.len());
    all
}

/// Compile-fail cases that do not lex as Rust on purpose (rustc's own error is what the
/// case pins); they hold no template to round-trip.
const UNLEXABLE: &[&str] = &["js-template-literal.rs"];

/// Every template body in `files`, as `(name, body)`.
fn bodies_of(files: Vec<PathBuf>) -> Vec<(String, String)> {
    let mut all = Vec::new();
    for path in files {
        if path
            .file_name()
            .is_some_and(|name| UNLEXABLE.iter().any(|unlexable| name == *unlexable))
        {
            continue;
        }
        let source = fs::read_to_string(&path).expect("test files are UTF-8");
        let tokens: TokenStream = source
            .parse()
            .unwrap_or_else(|error| panic!("{}: lex error {error}", path.display()));
        let mut bodies = Vec::new();
        collect_bodies(tokens, &source, &mut bodies);
        for (index, body) in bodies.into_iter().enumerate() {
            all.push((format!("{} body {index}", path.display()), body));
        }
    }
    all
}
