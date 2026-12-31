//! `locksley migrate` end to end.
//!
//! `migrate/*.rs` are files with templates for Maud. Next to each are the file that `--write`
//! makes of it, what is printed without `--write`, and both reports. `same.rs` and `differs.rs`
//! are compiled before and after the conversion by `generated-tests`, which compares what they
//! render. `LOCKSLEY_BLESS=1 cargo nextest run -p locksley-cli` rewrites all but the inputs.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use tempfile::TempDir;

/// Runs `locksley migrate` in `dir` and returns the exit status, stdout and stderr.
fn migrate(dir: &TempDir, args: &[&str]) -> (i32, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_locksley"))
        .arg("migrate")
        .args(args)
        .current_dir(dir.path())
        .output()
        .expect("the binary runs");
    (
        status.code().expect("exited normally"),
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

/// A directory with `a.rs`.
fn project(source: &str) -> TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("a.rs"), source).expect("write");
    dir
}

fn read(dir: &TempDir, name: &str) -> String {
    fs::read_to_string(dir.path().join(name)).expect("read")
}

/// `a.rs` after `--write` with `args`.
fn written(source: &str, args: &[&str]) -> (i32, String, String) {
    let dir = project(source);
    let args = [&["--write"], args].concat();
    let (code, stdout, stderr) = migrate(&dir, &args);
    assert_eq!(stdout, "");
    (code, read(&dir, "a.rs"), stderr)
}

fn check(problems: &mut Vec<String>, path: &Path, actual: &str) {
    if std::env::var_os("LOCKSLEY_BLESS").is_some_and(|value| value == "1") {
        fs::write(path, actual).expect("write");
    } else if fs::read_to_string(path).unwrap_or_default() != actual {
        problems.push(format!("{} differs:\n{actual}", path.display()));
    }
}

#[test]
fn corpus() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/migrate");
    let mut problems = Vec::new();
    for (name, feature, status) in [
        ("same", "--datastar", 0),
        ("differs", "--datastar", 0),
        ("left", "--no-datastar", 1),
    ] {
        let source = fs::read_to_string(corpus.join(format!("{name}.rs"))).expect("read");
        let file = format!("{name}.rs");
        let dir = tempfile::tempdir().expect("temp dir");
        fs::write(dir.path().join(&file), &source).expect("write");

        let (code, printed, report) = migrate(&dir, &[feature, &file]);
        assert_eq!(code, status, "{name}: {report}");
        assert_eq!(read(&dir, &file), source, "{name} changed without --write");
        check(
            &mut problems,
            &corpus.join(format!("{name}.stdout")),
            &printed,
        );
        check(
            &mut problems,
            &corpus.join(format!("{name}.stderr")),
            &report,
        );

        let (code, stdout, report) = migrate(&dir, &[feature, "--write", &file]);
        assert_eq!((code, stdout.as_str()), (status, ""), "{name}: {report}");
        let converted = read(&dir, &file);
        check(
            &mut problems,
            &corpus.join(format!("{name}.converted.rs")),
            &converted,
        );
        check(
            &mut problems,
            &corpus.join(format!("{name}.write.stderr")),
            &report,
        );

        // What is printed is what `--write` puts into the file.
        let marker = format!("// {name}.rs:");
        let templates: Vec<_> = printed
            .split(&marker)
            .skip(1)
            .map(|template| template.split_once('\n').expect("a line").1.trim_end())
            .collect();
        assert!(templates.len() > 1, "{printed}");
        for template in templates {
            assert!(converted.contains(template), "{template}");
        }

        let (_, _, report) = migrate(&dir, &[feature, "--write", &file]);
        assert!(report.contains("0 templates converted"), "{name}: {report}");
        assert_eq!(read(&dir, &file), converted, "{name}: the second run");
    }
    assert!(
        problems.is_empty(),
        "{}\n(LOCKSLEY_BLESS=1 rewrites the files; review the diff)",
        problems.join("\n")
    );
}

#[test]
fn a_line_names_its_templates() {
    let source = "\
fn f() { (html! { p id=\"a\" {} }, super::html! { p id=\"b\" {} }) }
fn g() { locksley::html! { p #a { (html! { b id=\"c\" {} }) } } }
fn h() {
    html! {
        (html! { i id=\"d\" {} }) p id=\"e\" {}
    }
}
";
    let (code, text, _) = written(source, &["a.rs:1"]);
    assert_eq!(code, 0);
    let first = "fn f() { (locksley::html! { p #a {} }, locksley::html! { p #b {} }) }\n";
    let rest = source.split_once('\n').expect("a line").1;
    assert_eq!(text, format!("{first}{rest}"));

    // A template of Maud's inside one of Locksley's.
    let (code, text, _) = written(source, &["a.rs:2"]);
    let expected = source.replace("html! { b id=\"c\"", "locksley::html! { b #c");
    assert_eq!((code, text), (0, expected));

    // From the inside out.
    let dir = project(source);
    assert_eq!(migrate(&dir, &["--write", "a.rs:5"]).0, 0);
    let expected = source.replace("html! { i id=\"d\"", "locksley::html! { i #d");
    assert_eq!(read(&dir, "a.rs"), expected);
    assert_eq!(migrate(&dir, &["--write", "a.rs:4"]).0, 0);
    let text = read(&dir, "a.rs");
    assert!(
        text.contains("(locksley::html! { i #d {} })\n        p #e {}"),
        "{text}"
    );

    // Lines of one file count in the text as it was read.
    let (code, text, _) = written(source, &["a.rs:4", "a.rs:1", "a.rs:5", "a.rs:1"]);
    assert_eq!(code, 0);
    assert_eq!(text.matches("locksley::html!").count(), 5, "{text}");

    for (line, reason) in [
        ("a.rs:3", "found no `html!` that starts in this line"),
        ("a.rs:99", "found no `html!` that starts in this line"),
    ] {
        let (code, text, report) = written(source, &[line]);
        assert_eq!((code, text.as_str()), (1, source));
        assert!(
            report.contains(&format!("{reason}\n  --> {line}\n")),
            "{report}"
        );
    }
    let locksley = "fn f() { locksley::html! { p id=\"a\" {} } }\n";
    let (code, text, report) = written(locksley, &["a.rs:1"]);
    assert_eq!((code, text.as_str()), (1, locksley));
    assert!(
        report.contains("this `html!` is Locksley's already"),
        "{report}"
    );
}

#[test]
fn a_path_takes_what_is_visibly_mauds() {
    let source = "\
fn f() { html! { p id=\"a\" { (maud::html! { b id=\"b\" {} }) } } }
fn g() { ::maud::html! { p id=\"a\" { (html! { b id=\"b\" {} }) } } }
fn h() { locksley::html! { p { (html! { b id=\"b\" {} }) } } }
";
    let (code, text, report) = written(source, &["."]);
    assert_eq!(code, 1);
    let expected = "\
fn f() { html! { p id=\"a\" { (locksley::html! { b #b {} }) } } }
fn g() { ::locksley::html! { p #a { (locksley::html! { b #b {} }) } } }
fn h() { locksley::html! { p { (html! { b id=\"b\" {} }) } } }
";
    assert_eq!(text, expected);
    assert!(
        report.contains("not visible here whose `html!`"),
        "{report}"
    );
    assert!(report.contains("  --> ./a.rs:1\n"), "{report}");
    assert!(report.contains("2 templates converted, 1 not"), "{report}");
}

/// The code of a template is read with its file: the lints know the names in scope, comments
/// allow lints, and the configuration sets their levels.
#[test]
fn a_template_is_converted_in_its_file() {
    let source = "\
fn f(url: &str) -> Markup {
    maud::html! {
        // locksley: allow(quoted_checkable_name) kept
        p.\"a\" {}
        p.\"b\" {}
    }
}
";
    let (_, text, _) = written(source, &["a.rs"]);
    assert!(text.contains("p.\"a\" {}\n        p.b {}"), "{text}");
    let dir = project(source);
    let config = "[lints]\nquoted_checkable_name = \"allow\"\n";
    fs::write(dir.path().join("locksley.toml"), config).expect("write");
    migrate(&dir, &["--write", "a.rs"]);
    assert!(read(&dir, "a.rs").contains("p.\"b\" {}"));
}

#[test]
fn arguments() {
    let dir = project("fn f() { maud::html! { p {} } }\n");
    for (args, message) in [
        (&[][..], "name a file, a directory or a line"),
        (&["--diff", "a.rs"], "unknown option `--diff`"),
        (&["a.rs:0"], "they count from 1"),
        (&["a.rs:99999999999999999999999"], "there is no such line"),
        (&["a.rs:2:5"], "name the line without a column"),
        (&[".:3"], "a line needs a file"),
        (&["--config", "none.toml", "a.rs"], "none.toml"),
    ] {
        let (code, stdout, stderr) = migrate(&dir, args);
        assert_eq!((code, stdout.as_str()), (2, ""), "{args:?}");
        assert!(stderr.contains(message), "{args:?}: {stderr}");
    }
    let (code, stdout, _) = migrate(&dir, &["--help"]);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("usage: locksley migrate"));

    // One template is printed without a heading.
    let (code, stdout, _) = migrate(&dir, &["a.rs"]);
    assert_eq!((code, stdout.as_str()), (0, "locksley::html! { p {} }\n"));

    // Other files are still converted.
    for (name, text) in [
        ("lex.rs", "fn f() { maud::html! { p { } }"),
        ("mark.rs", "\u{feff}fn f() { maud::html! { p {} } }"),
        ("cr.rs", "fn f() {\r\n maud::html! { p {} } }"),
        ("old.rs", "fn f() {\r maud::html! { p {} } }"),
    ] {
        fs::write(dir.path().join(name), text).expect("write");
        let (code, stdout, stderr) = migrate(&dir, &[name, "none.rs", "a.rs"]);
        assert_eq!((code, stdout.as_str()), (2, "locksley::html! { p {} }\n"));
        assert!(stderr.contains(&format!("{name}:")), "{stderr}");
        assert!(stderr.contains("none.rs: "), "{stderr}");
    }
}

/// The line in the report of `--write` is one of the new text.
#[test]
fn a_call_that_stays_in_a_converted_one() {
    let source = "\
fn f() {
    maud::html! { p id=\"a\" title=\"a long title\" { b { \"some text\" } i { \"some text\" } b { \"x\" } }
        (locksley::html! { u {} }) }
}
fn g() { maud::html!(p) }
";
    let lines = ["a.rs:2", "a.rs:3", "a.rs:5"];
    let (code, text, report) = written(source, &lines);
    assert_eq!(code, 1);
    for (call, reason) in [
        // Its place is that of the template around it, in which it can move.
        ("locksley::html! {\n        p #a", "Locksley's already"),
        ("maud::html!(p)", "write it with braces"),
    ] {
        let before = text.split_once(call).expect("it stays").0;
        let line = before.matches('\n').count() + 1;
        let (_, place) = report.split_once(reason).expect("a reason");
        let place = place.lines().nth(1).expect("a place");
        assert_eq!(place, format!("  --> a.rs:{line}"), "{report}\n{text}");
    }

    // Without `--write`, it is one of the file.
    let dir = project(source);
    let args = lines;
    let (_, _, report) = migrate(&dir, &args);
    for place in ["already\n  --> a.rs:3\n", ".. }`\n  --> a.rs:5\n"] {
        assert!(report.contains(place), "{report}");
    }
}

/// An error in a template of Locksley's that stays is not one of the conversion.
#[test]
fn errors_of_other_templates_are_not_reported() {
    let source = "\
fn f() { maud::html! { p { (locksley::html! { b id=\"b\" {} }) } } }
fn g() { locksley::html! { p id=\"a\" {} } }
";
    let (code, _, report) = written(source, &["a.rs"]);
    assert_eq!(code, 0, "{report}");
    assert!(report.contains("0 errors"), "{report}");
}

#[test]
fn what_is_in_the_way() {
    for (source, line, place, reason) in [
        (
            "macro_rules! m { () => { html! { p {} } } }",
            "a.rs",
            "a.rs:1",
            "in the body of a `macro_rules!`",
        ),
        (
            "macro_rules! m { () => {\nhtml! { p {\n(html! { b {} }) } } } }",
            "a.rs:3",
            "a.rs:3",
            "in the body of a `macro_rules!`",
        ),
        (
            "fn f() { html!(p) }",
            "a.rs",
            "a.rs:1",
            "write it with braces",
        ),
        (
            "fn f() { maud::/* why */html! { p {} } }",
            "a.rs",
            "a.rs:1",
            "a comment stands in the macro's path",
        ),
        // The place is that of the error.
        (
            "fn f() { maud::html! {\np {}\np #a #b {} } }",
            "a.rs",
            "a.rs:3",
            "does not parse: duplicate id",
        ),
    ] {
        let (code, text, report) = written(source, &[line]);
        assert_eq!((code, text.as_str()), (1, source), "{report}");
        let place = format!("\n  --> {place}\n");
        assert!(
            report.contains(reason) && report.contains(&place),
            "{source}: {report}"
        );
    }

    // One in a macro of Maud's under another name can be converted on its own.
    let source = "use maud::html as m;\nfn f() { m! { p {\n(maud::html! { b id=\"b\" {} }) } } }\n";
    let (code, text, report) = written(source, &["a.rs:3"]);
    assert_eq!(code, 0, "{report}");
    let expected = source.replace("maud::html! { b id=\"b\"", "locksley::html! { b #b");
    assert_eq!(text, expected);
}

/// The lines of the note on moved blocks for templates with `heads`, one line each.
fn moved(heads: &[&str]) -> Vec<String> {
    let bodies: String = heads
        .iter()
        .map(|head| format!("    html! {{ {head} }};\n"))
        .collect();
    let source = format!("use maud::html;\nfn f() {{\n{bodies}}}\n");
    let (_, _, report) = migrate(&project(&source), &["--no-datastar", "a.rs"]);
    assert!(report.contains(" converted, 0 not;"), "{report}");
    let mut lines = report
        .lines()
        .skip_while(|line| !line.starts_with("note: the code in a moved block"))
        .skip(2)
        .take_while(|line| line.starts_with(' '));
    let mut moved = Vec::new();
    while let (Some(what), Some(place)) = (lines.next(), lines.next()) {
        moved.push(format!("{} {}", what.trim(), place.trim()));
    }
    moved
}

#[test]
fn blocks_that_run_earlier_are_reported() {
    for (head, expected) in [
        ("p title=(a) class={ (b) } {}", "`.{ .. }` before `title`"),
        ("p title=[a] id={ (b) } {}", "`#{ .. }` before `title`"),
        ("p hidden[a] id={ (b) };", "`#{ .. }` before `hidden`"),
        (
            "p TITLE={ @if a { \"x\" } } class={ (b) };",
            "`.{ .. }` before `title`",
        ),
        (
            "p title=(a) class={ @if b { \"x\" } };",
            "`.{ .. }` before `title`",
        ),
        ("p id={ (a) } class={ (b) };", "`.{ .. }` before `id`"),
        ("p #(a) class={ (b) };", "`.{ .. }` before `id`"),
        (
            "p title=(a) lang=(b) class={ (c) } dir=(d);",
            "`.{ .. }` before `title`, `lang`",
        ),
        (
            "p title=(a) TITLE=(b) class={ (c) };",
            "`.{ .. }` before `title`",
        ),
        // The text before it is no code, and the place is that of the element.
        (
            "p { \"x\" } p title=(a) class={ (b) };",
            "`.{ .. }` before `title`",
        ),
        (
            "p title=(html! { i title=(a) class={ (b) }; });",
            "`.{ .. }` before `title`",
        ),
    ] {
        assert_eq!(moved(&[head]), [format!("{expected}: a.rs:3")], "{head}");
    }
    assert_eq!(
        moved(&["p lang=(a) title=(b) id={ (c) } class={ (d) };"]),
        [
            "`#{ .. }` before `lang`, `title`: a.rs:3",
            "`.{ .. }` before `lang`, `title`, `id`: a.rs:3",
        ]
    );
    let head = "p title=(a) class={ (b) };";
    assert_eq!(
        moved(&[head, "p;", head]),
        ["`.{ .. }` before `title`: a.rs:3, 5"]
    );
}

/// Nothing runs in another order, or nothing runs at all.
#[test]
fn blocks_that_run_as_before_are_not_reported() {
    for head in [
        "p class={ \"a \" (b) } {}",
        "p class={ (a) } title=(b) {}",
        "p class={ (a) } id={ (b) } title=(c) {}",
        "p title=\"x\" class={ (a) } {}",
        "p title=(a) class={ \"b \" \"c\" } {}",
        "p title=(a) class=\"b\" id=\"c\" {}",
        "p title=(a) class={ (class::B) } {}",
        // Maud runs these first too.
        "p title=(a) .(b) #(c) {}",
        "p.a[b] id={ (c) } {}",
        // It stays where it is.
        "p.a title=(a) class={ (b) } {}",
        "p title=(a) class=(b) {}",
        "p title=(a) { i class={ (b) }; }",
    ] {
        assert_eq!(moved(&[head]), [""; 0], "{head}");
    }
}

/// Templates in the attributes of an element change places with them.
#[test]
fn moved_blocks_are_found_among_moved_templates() {
    let one = "html! { i title=(a) class={ (b) }; }";
    let none = "html! { i; i; }";
    for (head, expected) in [
        (
            format!("p title=({none}) lang=({one}) id={{ ({none}) }};"),
            vec![
                "`#{ .. }` before `title`, `lang`: a.rs:3",
                "`.{ .. }` before `title`: a.rs:3",
            ],
        ),
        (
            format!("p dir=\"x\" id={{ ({one}) }} {{ ({none}) }}"),
            vec!["`.{ .. }` before `title`: a.rs:3"],
        ),
    ] {
        assert_eq!(moved(&[&head]), expected, "{head}");
    }
}

#[test]
fn a_name_that_is_quoted_once_more_is_reported() {
    let source = "fn f() { maud::html! { p.\"Wide\" {} } }\n";
    let (_, _, report) = written(source, &["a.rs"]);
    assert!(!report.contains("quoted names"), "{report}");
    let source = "fn f() { maud::html! { p.\"Wide\" {} b.Wide {} } }\n";
    let (_, _, report) = written(source, &["a.rs"]);
    assert!(report.contains("`.\"Wide\"` a.rs:1"), "{report}");
}

/// Calls in one line are formatted as they stand in the new text.
#[test]
fn the_result_is_formatted() {
    for source in [
        "\
use maud::html;

fn page(title: &str) -> Markup {
    layout(html! { title { (title) \" | the shop of books\" } }, html! { h1 { (title) } })
}
",
        "\
use maud::html;

fn f() -> (M, M) {
    (html! { p { \"b\" }
  b {} }, html! { p { \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" } })
}
",
    ] {
        let dir = project(source);
        let (code, _, report) = migrate(&dir, &["--write", "a.rs"]);
        assert_eq!(code, 0, "{report}");
        let status = Command::new(env!("CARGO_BIN_EXE_locksley"))
            .args(["fmt", "--check", "a.rs"])
            .current_dir(dir.path())
            .status()
            .expect("the binary runs");
        assert!(status.success(), "{}", read(&dir, "a.rs"));
    }

    // The template of Locksley's around one stays as it was, also where it could be formatted.
    let source = "fn f() { locksley::html! { p   { (maud::html! { b id=\"b\" {} }) } } }\n";
    let (_, text, _) = written(source, &["a.rs"]);
    let expected = source.replace("maud::html! { b id=\"b\"", "locksley::html! { b #b");
    assert_eq!(text, expected);
}

/// The splice that the conversion writes for `col-2__e` is no value of the author's.
#[test]
fn a_class_constant_is_no_computed_value() {
    let source = "fn f() { maud::html! { p class=\"col-2__e\" {} } }\n";
    let (_, text, report) = written(source, &["a.rs"]);
    assert!(text.contains("p.(class::COL_2\u{b7}\u{b7}E)"), "{text}");
    assert!(!report.contains("for some values"), "{report}");
    for value in ["status::NAME", "class::Card", "NAME"] {
        let source = format!("fn f() {{ maud::html! {{ p.({value}) {{}} }} }}\n");
        let (_, _, report) = written(&source, &["a.rs"]);
        assert!(report.contains("for some values"), "{value}: {report}");
    }
}

/// What cannot be formatted is named, not its neighbours.
#[test]
fn what_is_not_formatted() {
    let source = "\
fn f() { (maud::html! { p   {} }, maud::html! { p {
\tb {} } }, maud::html! { p   {} }) }
fn g() {
    (maud::html! { p title=\"a\"
\tid=\"b\" {} }, maud::html! { p   {} })
}
";
    let (_, text, report) = written(source, &["a.rs"]);
    let formatted = text.matches("locksley::html! { p {} }").count();
    assert_eq!(formatted, 2, "{text}");
    assert_eq!(report.matches("not formatted").count(), 2, "{report}");
    // The second one has a tab, and the third one starts in a line that does.
    for line in ["1:", "2:"] {
        let place = format!("the template is left unchanged\n  --> a.rs:{line}");
        assert!(report.contains(&place), "{report}");
    }
}

/// The outcome does not depend on what else is in the file, which conversion leaves out.
#[test]
fn many_templates_in_a_file() {
    let template = |n: usize| {
        format!("fn f{n}() {{ maud::html! {{ p id=\"a{n}\" class=\"b\" {{ \"ü\" }} }} }}\n")
    };
    let source: String = (0..60).map(template).collect();
    let (code, text, _) = written(&source, &["a.rs"]);
    assert_eq!(code, 0);
    let expected: String = (0..60)
        .map(|n| format!("fn f{n}() {{ locksley::html! {{ p #a{n}.b {{ \"ü\" }} }} }}\n"))
        .collect();
    assert_eq!(text, expected);
}

#[cfg(unix)]
#[test]
fn files_that_are_named_in_other_ways() {
    let source = "fn f() { maud::html! { p id=\"a\" {} } }\n";
    let expected = "fn f() { locksley::html! { p #a {} } }\n";
    let dir = project(source);
    std::os::unix::fs::symlink("a.rs", dir.path().join("link.rs")).expect("symlink");
    let (code, _, report) = migrate(&dir, &["--write", "a.rs", "link.rs:1", "./a.rs"]);
    assert_eq!(code, 0);
    assert!(report.contains("1 template converted, 0 not"), "{report}");
    assert_eq!(read(&dir, "a.rs"), expected);
    assert!(dir.path().join("link.rs").is_symlink());

    let dir = project(source);
    fs::write(dir.path().join("b.rs:1"), source).expect("write");
    assert_eq!(migrate(&dir, &["--write", "b.rs:1"]).0, 0);
    assert_eq!(read(&dir, "b.rs:1"), expected);
}

/// What cannot be written is reported, and the others are written.
#[test]
fn a_file_that_cannot_be_written() {
    let source = "fn f() { maud::html! { p id=\"a\" {} } }\n";
    let dir = project(source);
    fs::write(dir.path().join("b.rs"), source).expect("write");
    let path = dir.path().join("a.rs");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).expect("read-only");
    let (code, _, report) = migrate(&dir, &["--write", "."]);
    assert_eq!(code, 2);
    assert!(report.contains("a.rs: the file is read-only"), "{report}");
    assert_eq!(read(&dir, "a.rs"), source);
    assert!(read(&dir, "b.rs").contains("locksley::html!"));
}

/// Every file is converted, also when nobody reads the report.
#[test]
fn a_closed_stderr() {
    let source = "fn f() { maud::html! { p id=\"a b\" {} } }\n";
    let dir = project(source);
    fs::write(dir.path().join("b.rs"), source).expect("write");
    let (reader, writer) = std::io::pipe().expect("a pipe");
    drop(reader);
    let status = Command::new(env!("CARGO_BIN_EXE_locksley"))
        .args(["migrate", "--write", "none.rs", "a.rs", "b.rs"])
        .current_dir(dir.path())
        .stderr(writer)
        .status()
        .expect("the binary runs");
    assert_eq!(status.code(), Some(2));
    for name in ["a.rs", "b.rs"] {
        assert!(read(&dir, name).contains("locksley::html!"), "{name}");
    }
}
