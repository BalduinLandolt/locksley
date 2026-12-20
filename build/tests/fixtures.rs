//! `locksley-build` on the fixture directories in `tests/fixtures/`: each has `actions/`
//! (the action files), optionally `app.js` (the entry module), and the expected result:
//! `expected.rs` (the generated stubs) or `expected.txt` (the build error message).
//!
//! After an intended change, rewrite the expected files with
//! `LOCKSLEY_BLESS=1 cargo nextest run -p locksley-build` and review the diff.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

/// Runs the build step on a fixture; the generated code or the error message.
fn run(name: &str) -> Result<String, String> {
    let dir = format!("tests/fixtures/{name}");
    let mut actions = locksley_build::actions(format!("{dir}/actions"));
    let entry = format!("{dir}/app.js");
    if Path::new(&entry).exists() {
        actions = actions.entry(entry);
    }
    actions.generate().map_err(|error| error.to_string())
}

fn compare(path: &str, actual: &str) {
    if std::env::var_os("LOCKSLEY_BLESS").is_some() {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(path)
        .unwrap_or_else(|_| panic!("{path} is missing; run with LOCKSLEY_BLESS=1"));
    assert_eq!(
        actual, expected,
        "{path} differs; run with LOCKSLEY_BLESS=1 and review the diff"
    );
}

/// A fixture that generates stubs: they match `expected.rs` and are rustfmt-clean.
fn ok(name: &str) {
    let code = run(name).unwrap_or_else(|error| panic!("{name} failed:\n{error}"));
    compare(&format!("tests/fixtures/{name}/expected.rs"), &code);
    assert_rustfmt_clean(name, &code);
}

/// A fixture that fails: the message matches `expected.txt`.
fn err(name: &str) {
    let message = match run(name) {
        Ok(code) => panic!("{name} generated code instead of failing:\n{code}"),
        Err(message) => message,
    };
    compare(&format!("tests/fixtures/{name}/expected.txt"), &message);
}

fn assert_rustfmt_clean(name: &str, code: &str) {
    use std::io::Write as _;
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("rustfmt on PATH (the dev shell has it)");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(code.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "rustfmt failed on {name}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        code,
        "the stubs of {name} are not rustfmt-clean"
    );
}

#[test]
fn valid_files_generate_stubs() {
    ok("valid");
}

#[test]
fn jsdoc_kinds() {
    ok("jsdoc-kinds");
}

#[test]
fn return_kind_without_returns_tag() {
    ok("returns");
}

#[test]
fn syntax_error_names_file_line_and_column() {
    err("syntax-error");
}

#[test]
fn rejected_export_forms() {
    err("export-forms");
}

#[test]
fn rejected_parameters() {
    err("parameters");
}

#[test]
fn reserved_and_invalid_names() {
    err("names");
}

#[test]
fn duplicate_name_across_files() {
    err("duplicate");
}

#[test]
fn jsdoc_errors() {
    err("jsdoc-errors");
}

#[test]
fn entry_module_missing_an_import() {
    err("entry-missing");
}

#[test]
fn entry_module_imports_with_query_or_typo_and_namespaces() {
    err("entry-imports");
}

#[test]
fn doc_summary_is_one_plain_line() {
    ok("doc-markdown");
    let code = run("doc-markdown").unwrap();
    // No doc line opens a code fence, and no control character survives.
    for line in code.lines() {
        let doc = line.strip_prefix("///").map(str::trim_start);
        assert!(
            !doc.is_some_and(|doc| doc.starts_with("```") || doc.starts_with("~~~")),
            "a doc line opens a fence: {line}"
        );
    }
    assert!(!code.contains('\r') && !code.contains('\t'));
}

#[test]
fn line_and_column_after_non_ascii_text() {
    err("syntax-error-non-ascii");
}

/// A directory with one action file of this name.
fn dir_with_file(test: &str, name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("locksley-build-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(name), "export function injected(_) {}\n").unwrap();
    dir
}

#[test]
fn file_names_cannot_inject_rust() {
    for (index, name) in [
        "x\npub fn injected() {}\n.js",
        "a b.js",
        "café.js",
        "a`b.js",
    ]
    .into_iter()
    .enumerate()
    {
        let dir = dir_with_file(&format!("name-{index}"), name);
        let error = locksley_build::actions(&dir).generate().unwrap_err();
        let [diagnostic] = error.diagnostics() else {
            panic!("one diagnostic expected for {name:?}: {error}");
        };
        assert!(
            diagnostic
                .message()
                .starts_with("an action file name has characters"),
            "{error}"
        );
        assert!(!diagnostic.file().contains('\n'), "{error}");
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn rejected_file_name_is_not_reported_again_by_the_entry_check() {
    let dir = dir_with_file("rejected-entry", "a b.js");
    let entry = dir.with_extension("app.js");
    fs::write(&entry, "import { action } from \"datastar\";\n").unwrap();
    let error = locksley_build::actions(&dir)
        .entry(&entry)
        .generate()
        .unwrap_err();
    let [diagnostic] = error.diagnostics() else {
        panic!("only the file name error expected: {error}");
    };
    assert!(
        diagnostic
            .message()
            .starts_with("an action file name has characters"),
        "{error}"
    );
    fs::remove_dir_all(&dir).unwrap();
    fs::remove_file(&entry).unwrap();
}

#[test]
fn directory_path_cannot_inject_rust() {
    let dir = dir_with_file("dir-\nfn x() {}", "ok.js");
    let error = locksley_build::actions(&dir).generate().unwrap_err();
    assert!(
        error.diagnostics()[0]
            .message()
            .contains("contains a control character"),
        "{error}"
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn missing_directory() {
    let error = locksley_build::actions("tests/fixtures/does-not-exist")
        .generate()
        .unwrap_err();
    let [diagnostic] = error.diagnostics() else {
        panic!("one diagnostic expected: {error}");
    };
    assert_eq!(diagnostic.file(), "tests/fixtures/does-not-exist");
    assert_eq!(diagnostic.position(), None);
    assert!(
        diagnostic
            .message()
            .starts_with("cannot read the JS action directory")
    );
}

#[test]
fn diagnostics_carry_positions() {
    let error = locksley_build::actions("tests/fixtures/syntax-error/actions")
        .generate()
        .unwrap_err();
    let [diagnostic] = error.diagnostics() else {
        panic!("one diagnostic expected: {error}");
    };
    assert_eq!(
        diagnostic.file(),
        "tests/fixtures/syntax-error/actions/broken.js"
    );
    assert_eq!(diagnostic.position(), Some((5, 12)));
}

#[test]
fn write_skips_unchanged_output() {
    let dir = std::env::temp_dir().join(format!("locksley-build-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let out = dir.join("actions.rs");
    let actions = locksley_build::actions("tests/fixtures/valid/actions");
    actions.write(&out).unwrap();
    let first = fs::metadata(&out).unwrap().modified().unwrap();
    actions.write(&out).unwrap();
    assert_eq!(fs::metadata(&out).unwrap().modified().unwrap(), first);
    assert_eq!(
        fs::read_to_string(&out).unwrap(),
        actions.generate().unwrap()
    );
    fs::remove_dir_all(&dir).unwrap();
}
