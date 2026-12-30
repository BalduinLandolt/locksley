//! `locksley check` end to end, in a temporary directory.

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::{Value, json};
use tempfile::TempDir;

/// A directory with `a.rs` (and nothing above it configures anything).
fn project(source: &str) -> TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    write(&dir, "a.rs", source);
    dir
}

fn write(dir: &TempDir, name: &str, text: &str) {
    fs::write(dir.path().join(name), text).expect("write");
}

fn locksley(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_locksley"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the binary runs")
}

/// Runs `locksley check` with `args` and returns the exit status, stdout and stderr.
fn check(dir: &TempDir, args: &[&str]) -> (i32, String, String) {
    let args: Vec<&str> = ["check"].iter().chain(args).copied().collect();
    let output = locksley(dir.path(), &args);
    (
        output.status.code().expect("exited normally"),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The JSON records of `locksley check --format json` with `args`.
fn records(dir: &TempDir, args: &[&str]) -> Vec<Value> {
    let args: Vec<&str> = ["--format", "json"].iter().chain(args).copied().collect();
    let (_, stdout, stderr) = check(dir, &args);
    assert_eq!(stderr, "");
    stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a JSON object per line"))
        .collect()
}

/// The lints (`error` for a compile error) reported in `source`, with the feature
/// `datastar`.
fn lints(source: &str) -> Vec<String> {
    records(&project(source), &["--datastar", "-W", "class_alias"])
        .iter()
        .map(|record| record["lint"].as_str().unwrap_or("error").to_owned())
        .collect()
}

const QUOTED: &str = "fn f() -> Html {\n    html! { p.\"panel\" {} }\n}\n";

#[test]
fn text_output() {
    let dir = project(
        "fn f() -> Html {\n    html! { p.\"panel\" title=\"x\" .b {} }\n}\n\
         fn g() -> Html {\n    html! { p.\"card\" { (\"ü\") p.(class::A) {} } }\n}\n",
    );
    let (code, stdout, stderr) = check(&dir, &[]);
    assert_eq!(code, 1);
    assert_eq!(stderr, "");
    assert_eq!(
        stdout,
        "\
warning[quoted_checkable_name]: `.\"panel\"` skips the class check, and `panel` is a valid name
  --> ./a.rs:2:15
   = help: write `.panel`, which needs `class::PANEL`
   = note: fixable with `locksley check --fix`
   = note: `quoted_checkable_name` is warn by default; set it in locksley.toml, [lints]

error: `.b` comes after the attribute `title`: an element's `#id` and `.class`es come before \
its named attributes
  --> ./a.rs:2:33
   = help: write `p .\"panel\" .b title=\"x\" {}`
   = note: fixable with `locksley check --fix`

warning[quoted_checkable_name]: `.\"card\"` skips the class check, and `card` is a valid name
  --> ./a.rs:5:15
   = help: write `.card`, which needs `class::CARD`
   = note: fixable with `locksley check --fix`

error[constant_splice]: write `.a` instead of `.(class::A)`
  --> ./a.rs:5:31
   = help: `.a` is checked against the same constant when compiling; splices are for dynamic values
   = note: fixable with `locksley check --fix`
   = note: `constant_splice` is deny by default; set it in locksley.toml, [lints]

2 errors, 2 warnings
"
    );
}

#[test]
fn json_output() {
    // Columns count chars, `fix` counts bytes of the file.
    let source = "fn f() -> Html {\n    html! { (\"ü\") p.\"panel\" {} br /; }\n}\n";
    let dir = project(source);
    let records = records(&dir, &["a.rs"]);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0]["line"], 2);
    assert_eq!(records[0]["lint"], Value::Null);
    assert_eq!(records[0]["level"], "error");
    assert!(records[0].get("fix").is_none());

    let source = "fn f() -> Html {\n    html! { (\"ü\") p.\"panel\" {} }\n}\n";
    let records = self::records(&project(source), &["a.rs"]);
    let start = source.find("\"panel\"").expect("in the source");
    assert_eq!(
        records,
        [json!({
            "file": "a.rs",
            "line": 2,
            "column": 21,
            "end_line": 2,
            "end_column": 28,
            "level": "warning",
            "lint": "quoted_checkable_name",
            "message": "`.\"panel\"` skips the class check, and `panel` is a valid name",
            "help": ["write `.panel`, which needs `class::PANEL`"],
            "fix": { "start": start, "end": start + 7, "replacement": "panel" },
        })]
    );
}

#[test]
fn a_byte_order_mark_and_crlf_keep_the_positions() {
    let source = "\u{feff}fn f() -> Html {\r\n    html! { p.\"panel\" {} }\r\n}\r\n";
    let records = records(&project(source), &[]);
    assert_eq!(
        (&records[0]["line"], &records[0]["column"]),
        (&json!(2), &json!(15))
    );
    assert_eq!(
        records[0]["fix"]["start"],
        source.find("\"panel\"").expect("there")
    );
    let records = self::records(&project("\u{feff}html! { p.\"a\" {} }"), &[]);
    assert_eq!(records[0]["column"], 11);
}

#[test]
fn exit_status() {
    let clean = project("fn f() -> Html {\n    html! { p.panel {} }\n}\n");
    assert_eq!(check(&clean, &[]), (0, String::new(), String::new()));
    assert_eq!(check(&project(QUOTED), &[]).0, 0);
    assert_eq!(check(&project(QUOTED), &["-D", "warnings"]).0, 1);
    assert_eq!(check(&project("fn f() { html! { p } }"), &[]).0, 1);

    let (code, stdout, stderr) = check(&project("fn f() { section#id }"), &[]);
    assert_eq!((code, stdout.as_str()), (2, ""));
    assert!(
        stderr.contains("a.rs:1:10: the file does not lex as Rust"),
        "{stderr}"
    );
    let (code, _, stderr) = check(&clean, &["missing.rs"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("missing.rs"), "{stderr}");

    for args in [
        &["--nope"][..],
        &["--format", "xml"],
        &["--format"],
        &["--datastar=yes"],
        &["-W"],
        &["-W", "warnings"],
        &["--strict"],
    ] {
        let (code, _, stderr) = check(&clean, args);
        assert_eq!(code, 2, "{args:?}");
        assert!(stderr.contains("--help"), "{args:?}: {stderr}");
    }
    let (code, _, stderr) = check(&clean, &["-D", "poling"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("did you mean `polling`?"), "{stderr}");
}

#[test]
fn help_lists_the_lints() {
    let (code, stdout, _) = check(&project(""), &["--help"]);
    assert_eq!(code, 0);
    for lint in locksley_syntax::lint::REGISTRY {
        assert!(stdout.contains(lint.name), "{}", lint.name);
        assert!(stdout.contains(lint.summary), "{}", lint.name);
    }
}

#[test]
fn levels() {
    let dir = project(QUOTED);
    let level = |args: &[&str]| -> Option<String> {
        let records = records(&dir, args);
        records
            .first()
            .map(|record| record["level"].as_str().expect("a level").to_owned())
    };
    let name = "quoted_checkable_name";
    assert_eq!(level(&[]).as_deref(), Some("warning"));
    assert_eq!(level(&["-D", name]).as_deref(), Some("error"));
    assert_eq!(
        level(&["-Dquoted_checkable_name"]).as_deref(),
        Some("error")
    );
    assert_eq!(level(&["-A", name]), None);
    // A later flag wins, except that `-D warnings` applies to what is a warning then.
    assert_eq!(level(&["-A", name, "-W", name]).as_deref(), Some("warning"));
    assert_eq!(
        level(&["-D", "warnings", "-W", name]).as_deref(),
        Some("error")
    );
    assert_eq!(level(&["-D", "warnings", "-A", name]), None);

    write(
        &dir,
        "locksley.toml",
        "[lints]\nquoted_checkable_name = \"deny\"\n",
    );
    assert_eq!(level(&[]).as_deref(), Some("error"));
    assert_eq!(level(&["-W", name]).as_deref(), Some("warning"));
    write(
        &dir,
        "locksley.toml",
        "[lints]\nquoted_checkable_name = \"allow\"\n",
    );
    assert_eq!(level(&[]), None);
    assert_eq!(level(&["-D", "warnings"]), None);
}

#[test]
fn compile_errors_have_no_level() {
    let dir = project("fn f() { html! { p title=\"x\" .b {} } }");
    let records = records(&dir, &["-A", "quoted_checkable_name"]);
    assert_eq!(records[0]["level"], "error");
}

#[test]
fn configuration_file() {
    let source = "fn f() -> Html {\n    html! { p data-nope=\"x\" {} }\n}\n";
    let dir = project(source);
    assert_eq!(check(&dir, &[]).0, 0);
    assert_eq!(check(&dir, &["--datastar"]).0, 1);
    write(&dir, "locksley.toml", "datastar = true\nmax_width = 80\n");
    assert_eq!(check(&dir, &[]).0, 1);
    assert_eq!(check(&dir, &["--no-datastar"]).0, 0);

    let nested = dir.path().join("src/views");
    fs::create_dir_all(&nested).expect("mkdir");
    fs::write(nested.join("b.rs"), source).expect("write");
    assert_eq!(locksley(&nested, &["check"]).status.code(), Some(1));
    fs::write(dir.path().join("src/locksley.toml"), "").expect("write");
    assert_eq!(locksley(&nested, &["check"]).status.code(), Some(0));
    let explicit = ["check", "--config", "../../locksley.toml"];
    assert_eq!(locksley(&nested, &explicit).status.code(), Some(1));
}

/// The configuration that the book shows is valid.
#[test]
fn configuration_in_the_book() {
    let chapter = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../book/src/reference/checking.md"
    );
    let chapter = fs::read_to_string(chapter).expect("the chapter exists");
    let samples: Vec<&str> = chapter
        .split("```toml\n")
        .skip(1)
        .map(|rest| rest.split("```").next().expect("a first part"))
        .collect();
    assert!(!samples.is_empty());
    for sample in samples {
        let dir = project("");
        write(&dir, "locksley.toml", sample);
        assert_eq!(check(&dir, &[]), (0, String::new(), String::new()));
    }
}

#[test]
fn configuration_errors() {
    let dir = project(QUOTED);
    for (text, message) in [
        ("datastr = true", "unknown field `datastr`"),
        ("strict = false", "unknown field `strict`"),
        ("max_width = 0", "max_width"),
        ("datastar = ", "locksley.toml"),
        ("[lints]\npoling = \"warn\"", "did you mean `polling`?"),
        (
            "[lints]\npolling = \"error\"",
            "\"allow\", \"warn\" or \"deny\", not \"error\"",
        ),
    ] {
        write(&dir, "locksley.toml", text);
        for command in ["check", "fmt"] {
            let output = locksley(dir.path(), &[command]);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(2), "{command} {text}");
            assert!(stderr.contains(message), "{command} {text}: {stderr}");
        }
    }
    let (code, _, stderr) = check(&dir, &["--config", "none.toml"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("none.toml"), "{stderr}");
}

#[test]
fn fmt_reads_max_width() {
    let line = "html! { p title=\"a long title here\" lang=\"en\" { \"some text\" } }";
    let dir = project(&format!("fn f() -> Html {{\n    {line}\n}}\n"));
    let changes = |args: &[&str]| locksley(dir.path(), args).status.code() == Some(1);
    assert!(!changes(&["fmt", "--check"]));
    write(&dir, "locksley.toml", "max_width = 40\n");
    assert!(changes(&["fmt", "--check"]));
    assert!(!changes(&["fmt", "--check", "--max-width", "100"]));
}

#[test]
fn suppressions() {
    let allow = "// locksley: allow(quoted_checkable_name) from the legacy sheet";
    let source = format!(
        "fn f() -> Html {{\n    html! {{\n        {allow}\n        p.\"a\" {{}}\n        p.\"b\" {{}}\n    }}\n}}\n"
    );
    let found = records(&project(&source), &["-D", "warnings"]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["line"], 5);
    let source = source.replace(" from the legacy sheet", "");
    assert_eq!(
        lints(&source),
        [
            "suppression_without_reason",
            "quoted_checkable_name",
            "quoted_checkable_name"
        ]
    );

    assert!(
        lints(
            "// locksley: allow(local_signal_deserialized) filled in by hand\n\
         #[derive(Signals, Deserialize)]\nstruct S { _open: bool }\n\
         fn f() {\n    // locksley: allow(quoted_checkable_name) legacy\n    \
         let a = js! { @focus(# \"x\") };\n}\n\
         mod id { ids! {\n    a-(&'static str),\n    \
         // locksley: allow(id_family_overlap) never on one page\n    a-b-(i64),\n} }\n"
        )
        .is_empty()
    );
    // A statement does not cover the template in it.
    let source = format!("fn f() {{\n    {allow}\n    let a = html! {{ p.\"a\" {{}} }};\n}}");
    assert_eq!(lints(&source), ["quoted_checkable_name"]);
}

/// Every lint, with a `^` at each place where the book lets a comment allow it
/// (book/src/reference/checking.md, "Allowing a finding").
#[test]
fn every_lint_is_allowed_at_each_place() {
    let template = |lint, body| (lint, function(body));
    let file = |lint, source: &str| (lint, source.to_owned());
    let cases = [
        template("class_alias", "@let kind = class::OPEN; ^p ^.(kind) {}"),
        template(
            "client_routing",
            "^a title=\"x\" ^href=\"#\" data-on:click=js!{ $open = true } {}",
        ),
        template("constant_id_new", "^p ^#(Id::new(\"intro\")) {}"),
        template("constant_id_new", "^label ^for=(Id::new(\"intro\")) {}"),
        template(
            "constant_in_class_splice",
            "^p ^.(if open { class::OPEN } else { class::CLOSED }) {}",
        ),
        template("constant_splice", "^p .a ^.(class::OPEN) {}"),
        template("constant_splice", "^p title=\"x\" ^class=(class::OPEN) {}"),
        template(
            "data_show_without_hidden",
            "^p title=\"x\" ^data-show=js!{ $open } {}",
        ),
        template(
            "empty_signal_filter",
            "^pre ^data-json-signals=js!{ ^include = [] } {}",
        ),
        template(
            "empty_signal_filter",
            "^pre ^data-json-signals=js!{ include = [$q], ^exclude = \"\" } {}",
        ),
        template("family_splice", "^p ^#(id::book__(id)) {}"),
        file(
            "id_family_overlap",
            "mod id { ids! { row-(&'static str), ^row-(i64)-(i64) } }",
        ),
        template(
            "id_from_loop_index",
            "@for (i, book) in books.iter().enumerate() { ^li ^#book-(i) {} }",
        ),
        template("id_from_string", "^li ^#(format!(\"book-{}\", book.id)) {}"),
        template("id_list_of_one", "^p ^aria-labelledby=(#title) {}"),
        template("inline_handler", "^button ^onclick=\"history.back()\" {}"),
        file(
            "local_signal_deserialized",
            "^#[derive(Signals, Deserialize)] struct Search { query: String, ^_open: bool }",
        ),
        template(
            "polling",
            "^div ^data-on-interval__duration.60s=js!{ @get(Stock, signals = none) } {}",
        ),
        template("quoted_checkable_name", "^div ^.\"panel\" {}"),
        template(
            "quoted_checkable_name",
            "^p ^data-on:click=js!{ $a = 1; ^@focus(^# \"x\") } {}",
        ),
        template(
            "quoted_checkable_name",
            "^p ^aria-labelledby=(#y ^# \"x\") {}",
        ),
        file(
            "quoted_checkable_name",
            "fn f() { ^let a = ^js!{ ^@focus(# \"x\") }; }",
        ),
        template(
            "quoted_datastar_name",
            "^button ^\"data-on:click\"=js!{ $open = true } {}",
        ),
        template(
            "quoted_id_with_space",
            "^p ^aria-labelledby=# \"title hint\" {}",
        ),
        template(
            "script_style_splice",
            "script { \"let x = \\\"\" ^(json(name)) \"\\\";\" }",
        ),
        template(
            "signal_patch_filter_alone",
            "^div title=\"x\" ^data-on-signal-patch-filter=js!{ include = [$query] } {}",
        ),
        template("spaced_dot_in_name", "^div ^data-ignore__self .card {}"),
        template("spliced_id_reference", "^label ^for=#(id) {}"),
        template(
            "unknown_element_or_attribute",
            "p { ^input ^placehodler=\"Title\"; }",
        ),
        template("unknown_element_or_attribute", "^inptu title=\"x\" {}"),
        template(
            "url_from_string",
            "^a ^href=(format!(\"/books/{}\", book.id)) {}",
        ),
    ];

    for lint in locksley_syntax::lint::REGISTRY {
        // These two are about the comments themselves.
        if !["suppression_without_reason", "unknown_lint"].contains(&lint.name) {
            assert!(
                cases.iter().any(|(name, _)| *name == lint.name),
                "no case for {}",
                lint.name
            );
        }
    }

    let mut wrong = Vec::new();
    for (lint, marked) in &cases {
        let datastar = match *lint {
            "spaced_dot_in_name" => "--no-datastar",
            _ => "--datastar",
        };
        let reported = |source: &str| {
            records(&project(source), &[datastar, "-W", lint])
                .iter()
                .any(|record| record["lint"] == *lint)
        };
        assert!(
            reported(&marked.replace('^', "")),
            "{lint} is silent: {marked}"
        );
        for (at, _) in marked.match_indices('^') {
            let (before, after) = (&marked[..at], &marked[at + 1..]);
            let source = format!(
                "{}\n// locksley: allow({lint}) a reason\n{}",
                before.replace('^', ""),
                after.replace('^', "")
            );
            if reported(&source) {
                wrong.push(source);
            }
        }
    }
    assert!(wrong.is_empty(), "not allowed:\n{}", wrong.join("\n"));
}

#[test]
fn suppressions_stand_between_attributes() {
    let allow = "// locksley: allow(local_signal_deserialized) filled in by hand\n";
    let derive = "#[derive(Signals, Deserialize)]\n";
    for source in [
        format!("/// Doc.\n{allow}{derive}struct S {{ _a: bool }}"),
        format!("{derive}{allow}struct S {{ _a: bool }}"),
        format!("{derive}struct S {{\n/// Doc.\n{allow}_a: bool }}"),
        format!("{derive}struct S {{\n#[serde(rename = \"a\")]\n{allow}pub _a: bool }}"),
    ] {
        assert!(lints(&source).is_empty(), "{source}");
    }

    let allow = "// locksley: allow(quoted_checkable_name) legacy\n";
    let js = "js! { @focus(# \"x\") };";
    let source = format!("fn f() {{\n#[allow(unused)]\n{allow}let a = {js}\n}}");
    assert!(lints(&source).is_empty());
    // An associated constant is an item of its own; the `impl` does not cover it.
    let source = format!("impl X {{\n{allow}const A: Js = {js}\nconst B: Js = {js}\n}}");
    assert_eq!(lints(&source), ["quoted_checkable_name"]);
    let source = format!("{allow}impl X {{\nconst A: Js = {js}\n}}");
    assert_eq!(lints(&source), ["quoted_checkable_name"]);
}

#[test]
fn help_of_several_lines_is_indented() {
    let source = "fn f(a: bool) { html! { p.(if a\r\n&& b { class::A } else { class::B }) {} } }";
    let (_, stdout, _) = check(&project(source), &[]);
    assert!(stdout.contains("= help:"), "{stdout}");
    assert!(!stdout.contains('\r'), "{stdout}");
    let block = stdout.split("\n\n").next().expect("a block");
    let indented = |line: &str| line.starts_with("  ");
    assert!(block.lines().skip(1).all(indented), "{stdout}");
}

#[test]
fn names_in_scope() {
    let function = |head: &str, body: &str| lints(&format!("fn f({head}) {{ {body} }}"));
    let id = ["id_from_string"];
    assert_eq!(function("name: &str", "html! { p #(name) {} }"), id);
    assert_eq!(
        function("a: u8", "let name = a.to_string(); html! { p #(&name) {} }"),
        id
    );
    assert_eq!(
        function(
            "xs: &[X]",
            "for (i, x) in xs.iter().enumerate() { html! { p #row-(i) {} }; }"
        ),
        ["id_from_loop_index"]
    );
    assert_eq!(
        function(
            "x: X",
            "let (kind, n) = match x { A => (class::A, 1), _ => (class::B, 2) }; html! { p.(kind) {} }"
        ),
        ["class_alias"]
    );
    for (head, body) in [
        ("name: Id<'_>", "html! { p #(name) {} }"),
        (
            "name: &str",
            "let name = Id::new(name); html! { p #(name) {} }",
        ),
        ("name: &str", "xs.map(|name| html! { p #(name) {} })"),
        (
            "name: &str",
            "match x { X(name) => html! { p #(name) {} } }",
        ),
        (
            "name: &str",
            "match x { X(name) if name.ok() => html! { p #(name) {} } }",
        ),
        (
            "name: &str",
            "if let Some(name) = x { html! { p #(name) {} } }",
        ),
        ("name: &str", "for name in xs { html! { p #(name) {} }; }"),
        (
            "name: &str",
            "fn g(name: Id<'_>) { html! { p #(name) {} } }",
        ),
        (
            "name: &str",
            "let Some(name) = parse(name) else { return }; html! { p #(name) {} }",
        ),
        (
            "name: &str",
            "if let Some(name) = find(name) && show(html! { p #(name) {} }) {}",
        ),
        (
            "name: &str",
            "while let Some(name) = find(name) && show(html! { p #(name) {} }) {}",
        ),
        // Not looked into: `m!` may bind the name.
        ("name: &str", "m! { |name| html! { p #(name) {} } }"),
    ] {
        let found = function(head, body);
        assert!(found.is_empty(), "{body}: {found:?}");
    }
    // The scope ends with its block.
    assert_eq!(
        function("name: &str", "{ let name = 1; } html! { p #(name) {} }"),
        id
    );
    assert_eq!(
        lints("impl X { fn f(&self, name: &str) { html! { p #(name) {} } } }"),
        id
    );
}

#[test]
fn every_macro_is_checked() {
    let quoted = ["quoted_checkable_name"];
    for source in [
        "fn f() { html_lazy!(p.\"a\" {}) }",
        "fn f() { vec![locksley::html![p.\"a\" {}]] }",
        "const A: Html = html! { p.\"a\" {} };",
        "fn f() { html! { p { (row(html! { p.\"a\" {} })) } } }",
        "fn f() { html! { @let a = js!{ @focus(# \"x\") }; p data-on:click=(a) {} } }",
        "fn f( { html! { p.\"a\" {} } }".trim_end_matches('}'),
    ] {
        if source.parse::<proc_macro2::TokenStream>().is_ok() {
            assert_eq!(lints(source), quoted, "{source}");
        }
    }
    assert_eq!(lints("nonsense here html! { p.\"a\" {} }"), quoted);
    assert_eq!(lints("fn f() { js!{} }"), ["error"]);
    assert_eq!(lints("fn f() { js!{ $a === 1 } }"), ["error"]);
    assert_eq!(lints("mod id { ids! { A } }"), ["error"]);
    // Without the feature `js!` is another crate's macro.
    let dir = project("fn f() { js!{ a === 1 } }");
    assert_eq!(check(&dir, &[]).0, 0);
    for name in ["html", "html_lazy"] {
        let maud =
            format!("use maud::{name};\nfn f() {{ {name}! {{ p title=\"x\" .\"b\" {{}} }} }}");
        assert!(lints(&maud).is_empty());
        assert_eq!(fix(&maud, &[]).1, maud);
    }
    assert!(lints("fn f() { maud::html! { p.\"a\" {} } }").is_empty());
    assert!(lints("macro_rules! m { () => { html! { p.\"a\" {} } } }").is_empty());
}

#[test]
fn lints_wait_for_parse_errors() {
    assert_eq!(
        lints("fn f() { html! { p.\"a\" {} input type=; } }"),
        ["error"]
    );
}

#[test]
fn a_body_that_is_too_deep_is_an_error() {
    let deep = format!("{}{}", "{".repeat(200), "}".repeat(200));
    let (code, stdout, _) = check(&project(&format!("fn f() {{ html! {{ {deep} }} }}")), &[]);
    assert_eq!(code, 1);
    assert!(stdout.contains("it is not checked"), "{stdout}");
}

#[test]
fn local_signal_deserialized() {
    let name = "local_signal_deserialized";
    let example = &locksley_syntax::lint::find(name)
        .expect("registered")
        .example;
    assert_eq!(lints(example.wrong), [name]);
    assert!(lints(example.right).is_empty());
    for source in [
        "#[derive(Signals, serde::Deserialize)] struct S { _a: bool }",
        "#[derive(locksley::Signals)] #[derive(Deserialize)] struct S { a: u8, _a: bool }",
        "#[derive(Signals)] #[cfg_attr(feature = \"x\", derive(Deserialize))] struct S { _a: bool }",
        "fn f() { #[derive(Signals, Deserialize)] struct S { #[serde(rename = \"x\")] _a: bool } }",
    ] {
        assert_eq!(lints(source), [name], "{source}");
    }
    for source in [
        "#[derive(Signals)] struct S { _a: bool }",
        "#[derive(Deserialize)] struct S { _a: bool }",
        "#[derive(Signals, Deserialize)] struct S { a: bool }",
        "#[derive(Signals, Deserialize)] struct S { #[serde(skip)] _a: bool }",
        "#[derive(Signals, Deserialize)] struct S { #[serde(default)] _a: bool }",
        "#[derive(Signals, Deserialize)] #[serde(default)] struct S { _a: bool }",
        "#[derive(Signals, Deserialize)] struct S(bool);",
        "#[derive(Signals, Deserialize)] struct S { _a: Option<bool> }",
        "#[derive(Signals, Deserialize)] #[serde(from = \"Raw\")] struct S { _a: bool }",
        "#[derive(Signals, Deserialize)] #[serde(try_from = \"Raw\")] struct S { _a: bool }",
    ] {
        assert!(lints(source).is_empty(), "{source}");
    }
}

/// Runs `check --fix` with `args` on `source`: the exit status, the file, stdout and stderr.
/// Without errors a second run changes nothing.
fn fix(source: &str, args: &[&str]) -> (i32, String, String, String) {
    let dir = project(source);
    let args: Vec<&str> = ["--fix"].iter().chain(args).copied().collect();
    let (code, stdout, stderr) = check(&dir, &args);
    let read = || fs::read_to_string(dir.path().join("a.rs")).expect("read");
    let fixed = read();
    if code != 2 {
        let (_, _, again) = check(&dir, &args);
        assert_eq!(again, "", "a second run fixes nothing");
        assert_eq!(read(), fixed);
    }
    (code, fixed, stdout, stderr)
}

/// What `--strict-html` finds in the template `body`: the text it is about, the message and
/// the first help.
#[track_caller]
fn strict(body: &str) -> Vec<(String, String, String)> {
    let source = function(body);
    let lines: Vec<&str> = source.lines().collect();
    records(
        &project(&source),
        &["--datastar", "--strict-html", "-A", "inline_handler"],
    )
    .iter()
    .map(|record| {
        assert_eq!(record["lint"], "unknown_element_or_attribute", "{record}");
        let number = |name: &str| -> usize {
            let number = record[name].as_u64().expect("a number");
            usize::try_from(number).expect("small")
        };
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        (
            lines[number("line") - 1][number("column") - 1..number("end_column") - 1].to_owned(),
            text(&record["message"]),
            text(&record["help"][0]),
        )
    })
    .collect()
}

#[test]
fn strict_html_reports_unknown_names() {
    let quotes = |name: &str| {
        format!("an attribute that is not in the standards goes in quotes: `\"{name}\"`")
    };
    for (body, about, message, help) in [
        (
            "p { buton {} }",
            "buton",
            "there is no HTML element `buton`",
            "did you mean `button`?",
        ),
        (
            "wibble {}",
            "wibble",
            "there is no HTML or SVG element `wibble`",
            "the name of a custom element has a `-`",
        ),
        (
            "div { @if x { path d=\"M0\"; } }",
            "path",
            "there is no HTML element `path`",
            "`path` is an SVG element, which goes in `svg`",
        ),
        (
            "svg { g { div {} } }",
            "div",
            "there is no SVG element `div`",
            "`div` is an HTML element, which goes in the `foreignObject` of an `svg`",
        ),
        (
            "svg { cirle r=\"1\"; }",
            "cirle",
            "there is no SVG element `cirle`",
            "did you mean `circle`?",
        ),
        (
            "input placehodler=\"x\";",
            "placehodler",
            "`input` has no attribute `placehodler`",
            "did you mean `placeholder`?",
        ),
        (
            "p placeholder=\"x\" {}",
            "placeholder",
            "`p` has no attribute `placeholder`",
            "it is an attribute of `input`, `textarea`",
        ),
        (
            "div { BUTON; }",
            "BUTON",
            "there is no HTML element `BUTON`",
            "did you mean `button`?",
        ),
        (
            "p viewBox=\"0 0 1 1\" {}",
            "viewBox",
            "`p` has no attribute `viewBox`",
            "in SVG it is an attribute of `marker`, `pattern`, `svg`, `symbol`, `view`",
        ),
        (
            "link herf=\"/\";",
            "herf",
            "`link` has no attribute `herf`",
            "did you mean `href`?",
        ),
        (
            "p width=\"1\" {}",
            "width",
            "`p` has no attribute `width`",
            "it is an attribute of other elements",
        ),
        (
            "div type=\"a\" {}",
            "type",
            "`div` has no attribute `type`",
            "it is an attribute of other elements",
        ),
        (
            "p fill=\"red\" {}",
            "fill",
            "`p` has no attribute `fill`",
            "in SVG it is an attribute of every element",
        ),
        (
            "svg { script async {} }",
            "async",
            "`script` has no attribute `async`",
            "in HTML it is an attribute of `script`",
        ),
        (
            ".card href=\"/\" {}",
            "href",
            "`div` has no attribute `href`",
            "it is an attribute of `a`, `area`, `base`, `link`",
        ),
        (
            "p hx-get=\"/\" {}",
            "hx-get",
            "`p` has no attribute `hx-get`",
            &quotes("hx-get"),
        ),
        (
            "p aria-labeledby=\"x\" {}",
            "aria-labeledby",
            "`p` has no attribute `aria-labeledby`",
            "did you mean `aria-labelledby`?",
        ),
        (
            "svg viewBox=\"0 0 1 1\" { path stroke-widht=\"1\"; }",
            "stroke-widht",
            "`path` has no attribute `stroke-widht`",
            "did you mean `stroke-width`?",
        ),
        (
            "svg { foreignObject { circle r=\"1\"; } }",
            "circle",
            "there is no HTML element `circle`",
            "`circle` is an SVG element, which goes in `svg`",
        ),
        (
            "p onfoo=\"x\" {}",
            "onfoo",
            "`p` has no attribute `onfoo`",
            &quotes("onfoo"),
        ),
    ] {
        let expected = (about.to_owned(), message.to_owned(), help.to_owned());
        assert_eq!(strict(body), [expected], "{body}");
    }
    assert_eq!(strict("p { dvi foo=\"x\" { em bar=\"x\" {} } }").len(), 2);
    let example = &locksley_syntax::lint::find("unknown_element_or_attribute")
        .expect("in the registry")
        .example;
    assert_eq!(strict(example.wrong).len(), 1);
    assert_eq!(strict(example.right).len(), 0);
}

#[test]
fn strict_html_accepts_known_names() {
    for body in [
        "a.x #y href=\"/\" download title=[t] hidden[h] {}",
        "INPUT TYPE=\"text\" Required;",
        "center { font color=\"red\" {} }",
        "menu onshow=\"x()\" {}",
        "meta property=\"og:title\" content=\"x\";",
        "book-card author=\"x\" { p {} }",
        "nav role=\"navigation\" aria-label=\"x\" {}",
        "p \"hx-get\"=\"/\" \"x-data\" {}",
        "p \"data-custom\"=\"x\" data-show=js!{ $a } {}",
        "video onloadstart=\"x()\" playsinline {}",
        "p { math display=\"block\" { mrow { mi mathvariant=\"normal\" { \"x\" } } } }",
        "svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\" aria-hidden=\"true\" {
            path d=\"M0\" stroke-width=\"2\" stroke-linecap=\"round\";
            a href=\"/\" { text x=\"1\" { tspan dy=\"1\" { \"x\" } } }
            use xlink:href=\"#x\";
            foreignObject { div { p contenteditable=\"true\" {} } }
        }",
        "svg viewbox=\"0 0 1 1\" { lineargradient {} }",
        "svg { rect onshow=\"x()\" ondragexit=\"x()\" {} }",
        "html xmlns=\"http://www.w3.org/1999/xhtml\" prefix=\"og: https://ogp.me/ns#\" {}",
        "div typeof=\"Person\" { span property=\"name\" {} }",
        "table height=\"1\" { tr { td background=\"x\" {} } }",
        "svg { mask mask-type=\"alpha\" {} filter xlink:href=\"#a\" {} symbol xmlns=\"x\" {} g part=\"x\" xml:base=\"x\" {} }",
        // What a name with a quoted part stands for is unknown, and so is what goes in it.
        "div { my-\"card\" foo=\"x\" { rect {} p {} } }",
        "my-icon { svg slot=\"icon\" {} }",
        "path d=\"M0\"; g { circle r=\"1\"; } a { rect rx=\"1\"; }",
    ] {
        assert_eq!(strict(body), [], "{body}");
    }
    let dir = project(&function("p data-custom=\"x\" {}"));
    assert!(records(&dir, &["--strict-html"]).is_empty());
}

#[test]
fn strict_html_is_a_level() {
    let dir = project("fn f() -> Html {\n    html! { p foo=\"x\" {} }\n}\n");
    let level = |config: &str, args: &[&str]| -> Option<String> {
        write(&dir, "locksley.toml", config);
        records(&dir, args)
            .first()
            .map(|record| record["level"].as_str().expect("a level").to_owned())
    };
    let lint = "unknown_element_or_attribute";
    let at = |level: &str| format!("[lints]\n{lint} = \"{level}\"\n");
    assert_eq!(level("", &[]), None);
    assert_eq!(level("strict_html = false", &[]), None);
    assert_eq!(level("strict_html = true", &[]).as_deref(), Some("error"));
    assert_eq!(level("", &["--strict-html"]).as_deref(), Some("error"));
    let lowered = format!("strict_html = true\n{}", at("warn"));
    assert_eq!(level(&lowered, &[]).as_deref(), Some("warning"));
    assert_eq!(level("strict_html = true", &["-A", lint]), None);
    assert_eq!(level(&at("warn"), &[]).as_deref(), Some("warning"));
    assert_eq!(
        level(&at("allow"), &["--strict-html"]).as_deref(),
        Some("error")
    );
    assert_eq!(
        level("", &["--strict-html", "-W", lint]).as_deref(),
        Some("warning")
    );
}

#[test]
fn strict_html_can_be_allowed_in_one_place() {
    let allow = "// locksley: allow(unknown_element_or_attribute) read by the reader app\n";
    assert_eq!(strict(&format!("{allow} p foo=\"x\" bar=\"y\" {{}}")), []);
    assert_eq!(strict(&format!("{allow} blink2 {{}}")), []);
    let one = strict(&format!("p\n{allow} foo=\"x\"\n bar=\"y\" {{}}"));
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].0, "bar");
    let child = strict(&format!("{allow} p foo=\"x\" {{ em bar=\"y\" {{}} }}"));
    assert_eq!(child.len(), 1);
}

/// `body` in a function, as the formatter leaves it.
fn function(body: &str) -> String {
    format!("fn f() -> Html {{\n    html! {{\n        {body}\n    }}\n}}\n")
}

#[test]
fn fix_applies_and_formats() {
    let (code, fixed, stdout, stderr) = fix(
        &function("p title=\"x\" .\"b\" #\"a\" { (\"ü\") span.(class::C) {} }"),
        &["-D", "warnings"],
    );
    assert_eq!((code, stdout.as_str()), (0, ""), "{fixed}");
    assert_eq!(fixed, function("p.b #a title=\"x\" { (\"ü\") span.c {} }"));
    assert!(stderr.starts_with("./a.rs: "), "{stderr}");
    assert!(stderr.contains("fixes applied"), "{stderr}");
    assert!(stderr.contains("needs its constant"), "{stderr}");
}

#[test]
fn ids_that_rust_does_not_lex() {
    let dir = project(
        "mod id { locksley::ids! { ok, col-2__title, m-2e } }\n\
         fn f() -> Js<Str> {\n    js!{ #col-2__element }\n}\n",
    );
    let messages: Vec<String> = records(&dir, &["--datastar"])
        .iter()
        .map(|record| record["message"].as_str().expect("a message").to_owned())
        .collect();
    let message = |name: &str| {
        format!(
            "id name `{name}` does not compile unquoted: Rust reads its part that starts with a \
             digit as a malformed number"
        )
    };
    assert_eq!(messages, [message("m-2e"), message("col-2__element")]);
}

#[test]
fn fix_of_names_with_underscores() {
    let source = function(r#"p."m-2"."col-2__element" {}"#);
    assert_eq!(
        fix(&source, &[]).1,
        function(r#"p.m-2 ."col-2__element" {}"#)
    );
    let source = function(
        r#"p."card__title--active"."col-2__element".(class::CARD··TITLE).(class::COL_2··ELEMENT) {}"#,
    );
    let (code, fixed, stdout, _) = fix(&source, &[]);
    assert_eq!((code, stdout.as_str()), (0, ""), "{fixed}");
    assert_eq!(
        fixed,
        function(
            r#"p.card__title--active."col-2__element".card__title.(class::COL_2··ELEMENT) {}"#
        )
    );
}

#[test]
fn fix_leaves_the_rest_of_the_file_alone() {
    let untouched = "fn g()->Html{html!{p   title=\"x\"{}}}\n";
    let source = format!("{untouched}{}{untouched}", function("p.\"a\" {}"));
    let (_, fixed, _, _) = fix(&source, &[]);
    assert_eq!(
        fixed,
        format!("{untouched}{}{untouched}", function("p.a {}"))
    );

    let (_, fixed, _, stderr) = fix(&source, &["-A", "quoted_checkable_name"]);
    assert_eq!((fixed.as_str(), stderr.as_str()), (source.as_str(), ""));
    let source = function(
        "// locksley: allow(quoted_checkable_name) legacy\n        p.\"a\" title=\"x\" .b {}",
    );
    let (code, fixed, _, _) = fix(&source, &[]);
    assert_eq!(code, 0);
    assert_eq!(
        fixed,
        function(
            "// locksley: allow(quoted_checkable_name) legacy\n        p.\"a\".b title=\"x\" {}"
        )
    );
}

#[test]
fn fix_where_the_formatter_does_not_work() {
    for (source, expected) in [
        ("fn f() { html!(p.\"a\"  {}) }", "fn f() { html!(p.a  {}) }"),
        (
            "fn f() {\n\thtml! {\n\t\tp.\"a\"  {}\n\t}\n}",
            "fn f() {\n\thtml! {\n\t\tp.a  {}\n\t}\n}",
        ),
        (
            "fn f() { js! { @focus(#  \"x\") }; }",
            "fn f() { js! { @focus(#x) }; }",
        ),
    ] {
        assert_eq!(fix(source, &["--datastar"]).1, expected);
    }
    let nested = function("p { (row(html! { b title=\"x\" .\"a\" {} })) }");
    let (code, fixed, _, _) = fix(&nested, &[]);
    assert_eq!(code, 0);
    assert_eq!(
        fixed,
        function("p { (row(html! { b .a title=\"x\" {} })) }")
    );
}

#[test]
fn fix_prints_what_remains() {
    let source = function("p.\"a\" for=\"x y\" {}");
    let (code, fixed, stdout, _) = fix(&source, &["--format", "json"]);
    assert_eq!(code, 1);
    assert_eq!(fixed, function("p.a for=\"x y\" {}"));
    // Positions are those of the fixed file.
    let record: Value = serde_json::from_str(&stdout).expect("one record");
    assert_eq!(record["lint"], Value::Null);
    assert_eq!(
        (&record["line"], &record["column"]),
        (&json!(3), &json!(13))
    );
}

#[test]
fn fix_refuses_what_the_formatter_refuses() {
    for (source, reason) in [
        ("fn f() {\r\n html! { p.\"a\" {} }\r\n}", "CRLF"),
        ("\u{feff}fn f() { html! { p.\"a\" {} } }", "byte order mark"),
    ] {
        let (code, fixed, stdout, stderr) = fix(source, &[]);
        assert_eq!((code, fixed.as_str()), (2, source));
        assert!(
            stderr.contains(reason) && stderr.contains("not fixed"),
            "{stderr}"
        );
        assert!(stdout.contains("could not be applied"), "{stdout}");
    }
    // Without a fix there is nothing to refuse.
    assert_eq!(fix("fn f() {\r\n html! { p {} }\r\n}", &[]).0, 0);
}

#[test]
fn fix_moves_ids_before_it_shortens_values() {
    let source = function("p.\"a\" aria-labelledby=(id::X) #y {}");
    let (code, fixed, _, _) = fix(&source, &[]);
    assert_eq!(code, 0);
    assert_eq!(fixed, function("p.a #y aria-labelledby=#x {}"));
}

/// `data-bind:form ."c"` is an attribute and a class, `data-bind:form .c` one name.
#[test]
fn fix_keeps_a_class_after_a_data_name() {
    for (body, expected) in [
        (
            "p.\"a\"-b data-bind:form .\"c\"-d {}",
            "p.a-b.c-d data-bind:form {}",
        ),
        (
            "p.\"a\" data-bind:form .\"c\" {}",
            "p.a.c data-bind:form {}",
        ),
        // Whose id `#b` is, only the author knows.
        (
            "p aria-labelledby=#a #b data-bind:form .\"c\" {}",
            "p aria-labelledby=#a #b data-bind:form .\"c\" {}",
        ),
        (
            "p aria-labelledby=#a #b data-bind:form .\"c\"-d {}",
            "p aria-labelledby=#a #b data-bind:form .\"c\"-d {}",
        ),
        (
            "p aria-labelledby=#a #b data-bind:form .(class::C) {}",
            "p aria-labelledby=#a #b data-bind:form .(class::C) {}",
        ),
    ] {
        assert_eq!(
            fix(&function(body), &["--datastar"]).1,
            function(expected),
            "{body}"
        );
    }
}

#[test]
fn fix_writes_literal_attributes_as_names() {
    let source = function(
        "p aria-labelledby=\"a b\" id=\"x\" title=\"t\" class=\"mt-4 lead\" { label for=\"y\" {} }",
    );
    let (code, fixed, stdout, _) = fix(&source, &[]);
    assert_eq!((code, stdout.as_str()), (0, ""));
    let expected = "p #x.mt-4.lead aria-labelledby=(#a #b) title=\"t\" { label for=#y {} }";
    assert_eq!(fixed, function(expected));
}

/// A name that nothing checks can be a typo, so the author writes it.
#[test]
fn fix_writes_no_unchecked_name() {
    for body in [
        "p.bookList {}",
        "p #bookList {}",
        "p.md:flex {}",
        "p class=\"lead w-1/2\" {}",
        "p id=\"bookList\" {}",
        "p class={ \"a \" (b) } id={ \"a-\" (b) } {}",
        "label for=\"bookList\" {}",
        "label for=#bookList {}",
        "p aria-owns=\"a bookList\" {}",
        "html data-theme=(theme) {}",
    ] {
        let source = function(body);
        let dir = project(&source);
        for record in records(&dir, &["--datastar"]) {
            assert!(record.get("fix").is_none(), "{record}");
        }
        assert_eq!(fix(&source, &["--datastar"]).1, source);
    }
}

/// The bare `html!` inside is Maud's, by the `use` of the file.
#[test]
fn a_nested_template_of_maud_is_not_checked() {
    let inside = "locksley::html! { (html! { p.Foo {} }) (locksley::html! { p.Bar {} }) }";
    let source = format!("use maud::html;\nfn f() {{ {inside} }}\n");
    let records = records(&project(&source), &[]);
    let messages: Vec<_> = records
        .iter()
        .map(|record| record["message"].as_str())
        .collect();
    assert_eq!(messages, [Some("class name `Bar` cannot be checked")]);
}

#[test]
fn fix_goes_on_after_formatting() {
    let source = function("p.\"b\" \"data-bind:foo\"\"data-ignore\" {}");
    let (code, fixed, stdout, _) = fix(&source, &["--datastar"]);
    assert_eq!((code, stdout.as_str()), (0, ""));
    assert_eq!(fixed, function("p.b data-bind:foo data-ignore {}"));
}

/// Options of the backend actions with objects and lists of signals.
#[test]
fn objects_and_signal_lists_in_js() {
    let action = "@query(Search { page: 1 }, signals = [$query, $(signal::PAGE)], \
                  headers = { \"X-Csrf\": (token) }, retryInterval = 500)";
    let payload = "@post(Save, payload = { title: $title, nested: { n: 1 } })";
    let source = function(&format!(
        "p data-on:click=js!{{ {action} }} title=\"x\" {{}}"
    ));
    assert!(lints(&source).is_empty(), "{source}");
    assert!(lints(&format!("fn f() {{ js! {{ {action}; {payload} }}; }}")).is_empty());

    // A fix elsewhere in the element and one in an object leave the rest as it is.
    let tokens = |text: &str| text.split_whitespace().collect::<String>();
    let source = function(&format!(
        "p.\"a\" data-on:click=js!{{ {action}; {payload} }} {{}}"
    ));
    let (code, fixed, stdout, _) = fix(&source, &["--datastar"]);
    assert_eq!((code, stdout.as_str()), (0, ""));
    assert_eq!(tokens(&fixed), tokens(&source.replace("\"a\"", "a")));
    let source = "fn f() { js! { @post(Save, payload = { at: { id: # \"x\" } }) }; }";
    assert_eq!(lints(source), ["quoted_checkable_name"]);
    assert_eq!(
        fix(source, &["--datastar"]).1,
        "fn f() { js! { @post(Save, payload = { at: { id: #x } }) }; }"
    );
    let allowed = source.replace(
        "js! { ",
        "js! {\n// locksley: allow(quoted_checkable_name) legacy\n",
    );
    assert!(lints(&allowed).is_empty(), "{allowed}");
}

#[test]
fn fix_keeps_a_word_glued_to_a_string() {
    for body in [
        "p.\"panel\"hidden { \"x\" }",
        "p # \"panel\"hidden {}",
        "p \"data-ignore\"hidden {}",
        "label for=# \"x\"hidden {}",
        "p data-on:click=js!{ @focus(# \"x\"foo) } {}",
    ] {
        let source = function(body);
        let (code, fixed, _, _) = fix(&source, &["--datastar"]);
        assert_eq!((code, fixed), (1, source));
    }
}

/// The fix of each fixable lint's example leaves a file that is formatted, clean of the lint
/// and without a new error.
#[test]
fn fix_of_every_lint() {
    let fixable = locksley_syntax::lint::REGISTRY
        .iter()
        .filter(|lint| lint.fixable);
    for lint in fixable {
        let wrong = lint.example.wrong;
        let source = function(wrong);
        let allow_level = ["--datastar", "-W", lint.name];
        let before = records(&project(&source), &allow_level);
        let record = before.iter().find(|record| record["lint"] == lint.name);
        let record = record.unwrap_or_else(|| panic!("{} is silent", lint.name));
        assert!(record.get("fix").is_some(), "{}", lint.name);
        let (_, fixed, _, _) = fix(&source, &allow_level);
        let dir = project(&fixed);
        let after = records(&dir, &allow_level);
        assert!(
            after.iter().all(|record| !record["lint"].is_null()),
            "{fixed}"
        );
        assert!(
            after.iter().all(|record| record["lint"] != lint.name),
            "{fixed}"
        );
        let formatted = locksley(dir.path(), &["fmt", "--check"]);
        assert_eq!(formatted.status.code(), Some(0), "{fixed}");
    }
}
