//! The formatter corpus: every file under `tests/corpus/examples/` and
//! `tests/corpus/cases/` is formatted and checked against `tests/corpus/expected/` (same
//! relative path).
//!
//! `examples/` holds the 14 view files of a small sample app (a bookshop), hand-written in
//! the unformatted styles real code has: long heads, hand-wrapped heads, deep nesting,
//! `@match`, text runs with splices, `js!` values, id lists and id families, comments.
//! `cases/` holds hand-written files for single shapes and edge cases; the files meant to
//! have problems are named `error_*.rs`. Never run `locksley fmt` over the inputs: they
//! stay unformatted on purpose.
//!
//! For every file: the output equals the expected file; formatting it again changes
//! nothing; there are problems only in `error_*` files (and there at least one) and no
//! internal formatter errors; outside the templates the text is unchanged; and
//! `rustfmt --edition 2024 --check` accepts the output.
//!
//! `LOCKSLEY_BLESS=1 cargo nextest run -p locksley-fmt` rewrites the expected files.
//!
//! A second test formats every file at widths 30, 40, 60, 80 and 120 and checks the same
//! safety properties (no internal errors, problems only in `error_*` files, idempotence).

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use locksley_fmt::{Options, find_templates, format_file};

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

/// The `.rs` files under `dir`, recursively, sorted.
fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
        .map(|entry| entry.expect("readable directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// `(path relative to the corpus directory, source)` of every input file.
fn inputs() -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    rust_files(&corpus_dir().join("examples"), &mut files);
    let examples = files.len();
    assert_eq!(examples, 14, "the examples corpus must hold all 14 files");
    rust_files(&corpus_dir().join("cases"), &mut files);
    assert!(files.len() > examples + 5, "the cases corpus is missing");
    files
        .into_iter()
        .map(|path| {
            let source = fs::read_to_string(&path).expect("corpus files are UTF-8");
            let relative = path
                .strip_prefix(corpus_dir())
                .expect("corpus path")
                .to_owned();
            (relative, source)
        })
        .collect()
}

fn is_error_file(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with("error_"))
}

/// The byte ranges of the templates the formatter formats (its own discovery rules, so
/// skipped invocations such as `maud::html!` count as outside text).
fn template_groups(source: &str) -> Vec<(usize, usize)> {
    find_templates(source)
        .expect("corpus files lex")
        .into_iter()
        .map(|range| (range.start, range.end))
        .collect()
}

/// The text outside the template groups, one piece per gap.
fn outside(source: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut last = 0;
    for (start, end) in template_groups(source) {
        pieces.push(source[last..start].to_owned());
        last = end;
    }
    pieces.push(source[last..].to_owned());
    pieces
}

fn rustfmt_check(name: &str, source: &str) {
    let child = Command::new("rustfmt")
        .args(["--edition", "2024", "--check"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = child.unwrap_or_else(|error| {
        panic!("rustfmt is needed for the corpus test (run it in the dev shell): {error}")
    });
    child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(source.as_bytes())
        .expect("write to rustfmt");
    let output = child.wait_with_output().expect("rustfmt runs");
    assert!(
        output.status.success(),
        "{name}: rustfmt would change the formatted file:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

#[test]
fn corpus() {
    let bless = std::env::var_os("LOCKSLEY_BLESS").is_some_and(|value| value == "1");
    let options = Options::default();
    let mut failures = Vec::new();
    let mut templates = 0;
    let mut changed = 0;
    for (relative, source) in inputs() {
        let name = relative.display().to_string();
        let formatted =
            format_file(&source, &options).unwrap_or_else(|error| panic!("{name}: {error}"));

        for problem in &formatted.problems {
            assert!(
                !problem.message.contains("internal formatter error"),
                "{name}:{problem}"
            );
        }
        if is_error_file(&relative) {
            assert!(!formatted.problems.is_empty(), "{name}: expected problems");
        } else {
            assert!(
                formatted.problems.is_empty(),
                "{name}: unexpected problems: {:?}",
                formatted.problems
            );
        }

        let again = format_file(&formatted.output, &options)
            .unwrap_or_else(|error| panic!("{name} (second run): {error}"));
        assert_eq!(again.output, formatted.output, "{name}: not idempotent");
        assert_eq!(again.problems.len(), formatted.problems.len(), "{name}");

        assert_eq!(
            outside(&source),
            outside(&formatted.output),
            "{name}: text outside the templates changed"
        );
        let groups = template_groups(&source);
        let new_groups = template_groups(&formatted.output);
        assert_eq!(groups.len(), new_groups.len(), "{name}");
        changed += groups
            .iter()
            .zip(&new_groups)
            .filter(|((start, end), (new_start, new_end))| {
                source[*start..*end] != formatted.output[*new_start..*new_end]
            })
            .count();
        templates += groups.len();

        rustfmt_check(&name, &formatted.output);

        let expected_path = corpus_dir().join("expected").join(&relative);
        if bless {
            fs::create_dir_all(expected_path.parent().expect("parent")).expect("mkdir");
            fs::write(&expected_path, &formatted.output).expect("write expected");
        } else {
            match fs::read_to_string(&expected_path) {
                Ok(expected) if expected == formatted.output => {}
                Ok(_) => failures.push(format!("{name}: output differs from expected")),
                Err(error) => failures.push(format!("{name}: {error}")),
            }
        }
    }
    assert!(templates > 130, "only {templates} templates in the corpus");
    eprintln!("corpus: {templates} templates, {changed} changed by formatting");
    assert!(
        failures.is_empty(),
        "{}\n(LOCKSLEY_BLESS=1 rewrites the expected files; review the diff)",
        failures.join("\n")
    );
}

/// Every corpus file at narrower and wider widths: no internal formatter errors, problems
/// only in `error_*` files, and idempotent. (The token, comment and parse checks run
/// inside `format_file`; a template failing one is reported as an internal error.)
#[test]
fn corpus_at_several_widths() {
    for max_width in [30, 40, 60, 80, 120] {
        let options = Options { max_width };
        for (relative, source) in inputs() {
            let name = format!("{} at width {max_width}", relative.display());
            let formatted =
                format_file(&source, &options).unwrap_or_else(|error| panic!("{name}: {error}"));
            for problem in &formatted.problems {
                assert!(
                    !problem.message.contains("internal formatter error"),
                    "{name}:{problem}"
                );
            }
            assert!(
                is_error_file(&relative) || formatted.problems.is_empty(),
                "{name}: unexpected problems: {:?}",
                formatted.problems
            );
            let again = format_file(&formatted.output, &options)
                .unwrap_or_else(|error| panic!("{name} (second run): {error}"));
            assert_eq!(again.output, formatted.output, "{name}: not idempotent");
        }
    }
}
