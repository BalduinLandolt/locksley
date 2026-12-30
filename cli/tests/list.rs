//! `locksley list` end to end, in a temporary directory.

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::{Value, json};
use syn::{Item, Type};
use tempfile::TempDir;

fn project(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    for (name, text) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().expect("a parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }
    dir
}

fn list(dir: &TempDir, args: &[&str]) -> (i32, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_locksley"))
        .arg("list")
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

#[track_caller]
fn entries(dir: &TempDir, args: &[&str]) -> Vec<Value> {
    let args: Vec<&str> = ["--format", "json"].iter().chain(args).copied().collect();
    let (code, stdout, stderr) = list(dir, &args);
    assert_eq!((code, stderr.as_str()), (0, ""));
    stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a JSON object per line"))
        .collect()
}

/// `(name, number of uses)` of each entry of `kind` in `source`, with the feature
/// `datastar`.
#[track_caller]
fn uses(kind: &str, source: &str) -> Vec<(String, usize)> {
    entries(&project(&[("a.rs", source)]), &[kind, "--datastar"])
        .iter()
        .map(|entry| {
            (
                entry["name"].as_str().expect("a name").to_owned(),
                entry["uses"].as_array().expect("uses").len(),
            )
        })
        .collect()
}

fn owned(expected: &[(&str, usize)]) -> Vec<(String, usize)> {
    expected
        .iter()
        .map(|(name, count)| ((*name).to_owned(), *count))
        .collect()
}

const DECLARATIONS: &str = "\
locksley::ids! {
    /// The title.
    page-title,
    book-(i64),
}

#[derive(Signals)]
struct CartSignals {
    cart_total: i64,
    _open: bool,
    #[signals(server)]
    query: Cow<'static, str>,
    price: Price,
}

#[derive(Signals)]
#[signals(patch)]
struct CartPatch {
    cart_total: i64,
}
";

const VIEWS: &str = "\
fn cart(book: &Book) -> Html {
    html! {
        h1.title.\"md:flex\" #page-title { \"Cart\" }
        @if open {
            p.title #book-(book.id) aria-labelledby=#page-title {}
        }
        button data-on:click__once=js!{ $cart_total = 0; @focus(#page-title) } {}
        p data-show=js!{ $_open } {}
    }
}
";

const NOTE: &str = "
Not counted are, for example, uses in Rust code (`id::X`, `id!{ .. }`), in `macro_rules!`, in
strings and in the values of `class=..` and `id=..`. A name with 0 uses can be in use.
";

#[track_caller]
fn without_note(stdout: &str) -> &str {
    stdout.strip_suffix(NOTE).expect("the note at the end")
}

fn shop() -> TempDir {
    project(&[
        ("locksley.toml", "datastar = true\n"),
        ("src/declarations.rs", DECLARATIONS),
        ("src/views.rs", VIEWS),
    ])
}

#[test]
fn text_output() {
    let (code, stdout, stderr) = list(&shop(), &["src"]);
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(
        without_note(&stdout),
        "\
class     md:flex                  1 use   src/views.rs:3:17
class     title                    2 uses  src/views.rs:3:11
id        book-(i64)               1 use   declared src/declarations.rs:4:5
id        page-title               3 uses  declared src/declarations.rs:3:5
signal    $_open: Bool, local      1 use   declared src/declarations.rs:10:5
signal    $cart_total: Num         1 use   declared src/declarations.rs:9:5
signal    $price: unknown (Price)  0 uses  declared src/declarations.rs:13:5
signal    $query: Str, server      0 uses  declared src/declarations.rs:12:5
datastar  data-on:click__once      1 use   src/views.rs:7:16
datastar  data-show                1 use   src/views.rs:8:11
"
    );
}

#[test]
fn json_output() {
    let dir = shop();
    let place = |file: &str, line: usize, column: usize| -> Value {
        json!({ "file": file, "line": line, "column": column })
    };
    let views = "src/views.rs";
    assert_eq!(
        entries(&dir, &["classes", "ids", "src"]),
        [
            json!({ "kind": "class", "name": "md:flex", "uses": [place(views, 3, 17)], "uses_complete": false }),
            json!({
                "kind": "class",
                "name": "title",
                "uses": [place(views, 3, 11), place(views, 5, 14)], "uses_complete": false,
            }),
            json!({
                "kind": "id",
                "name": "book-(i64)",
                "declared": [place("src/declarations.rs", 4, 5)],
                "uses": [place(views, 5, 21)], "uses_complete": false,
            }),
            json!({
                "kind": "id",
                "name": "page-title",
                "declared": [place("src/declarations.rs", 3, 5)],
                "uses": [place(views, 3, 28), place(views, 5, 53), place(views, 7, 65)], "uses_complete": false,
            }),
        ]
    );
    let signals = entries(&dir, &["signals", "src"]);
    assert_eq!(
        signals[1],
        json!({
            "kind": "signal",
            "name": "cart_total",
            "declared": [{
                "file": "src/declarations.rs",
                "line": 9,
                "column": 5,
                "struct": "CartSignals",
                "type": "i64",
                "signal_kind": "Num",
                "server": false,
                "local": false,
            }],
            "uses": [place(views, 7, 41)], "uses_complete": false,
        })
    );
    assert_eq!(signals[2]["declared"][0]["signal_kind"], "unknown");
    assert_eq!(signals[3]["declared"][0]["type"], "Cow<'static, str>");
    assert_eq!(signals[3]["declared"][0]["server"], true);
    assert_eq!(
        entries(&dir, &["datastar", "src"])[0],
        json!({
            "kind": "datastar",
            "name": "data-on:click__once",
            "plugin": "on",
            "key": "click",
            "modifiers": ["once"],
            "uses": [place(views, 7, 16)], "uses_complete": false,
        })
    );
}

#[test]
fn signal_kinds_are_those_of_the_runtime() {
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("../locksley/src/js.rs");
    let runtime = fs::read_to_string(runtime).expect("the runtime's source");
    let runtime = syn::parse_file(&runtime).expect("parses");
    let mut types: Vec<(String, String)> = Vec::new();
    for item in &runtime.items {
        match item {
            Item::Macro(item) if item.mac.path.is_ident("signal_type") => {
                let rows = item.mac.tokens.to_string();
                // The commas in `Cow<'_, str>` separate no rows.
                for row in rows.split("=>").collect::<Vec<_>>().windows(2) {
                    let ty = match row[0].split_once(',') {
                        Some((kind, ty)) if ["Bool", "Num", "Str"].contains(&kind.trim()) => ty,
                        _ => row[0],
                    };
                    let kind = row[1].split(',').next().expect("a kind");
                    types.push((ty.trim().to_owned(), kind.trim().to_owned()));
                }
            }
            Item::Impl(item) => {
                let is_signal_type = item.trait_.as_ref().is_some_and(|(path, _)| {
                    path.segments
                        .last()
                        .is_some_and(|last| last.ident == "SignalType")
                });
                if let (true, Type::Path(ty)) = (is_signal_type, &*item.self_ty) {
                    assert!(ty.path.is_ident("f64"), "a new implementation by hand");
                    types.push(("f64".to_owned(), "Num".to_owned()));
                }
            }
            _ => {}
        }
    }
    assert!(types.len() >= 12, "{types:?}");

    let mut source = "#[derive(Signals)]\nstruct All {\n".to_owned();
    for (index, (ty, _)) in types.iter().enumerate() {
        source.push_str(&format!("    s{index:02}: {ty},\n"));
    }
    source.push_str("}\n");
    let found: Vec<String> = entries(&project(&[("a.rs", &source)]), &["signals", "--datastar"])
        .iter()
        .map(|entry| {
            let kind = &entry["declared"][0]["signal_kind"];
            kind.as_str().expect("a kind").to_owned()
        })
        .collect();
    let expected: Vec<String> = types.iter().map(|(_, kind)| kind.clone()).collect();
    assert_eq!(found, expected, "{source}");
}

#[test]
fn types_that_are_no_signals_are_unknown() {
    for ty in [
        "u64",
        "f32",
        "usize",
        "Option<String>",
        "Cow<'static, [u8]>",
        "&'static [u8]",
    ] {
        let source = format!("#[derive(locksley::Signals)] struct S {{ a: {ty} }}");
        let dir = project(&[("a.rs", &source)]);
        let found = entries(&dir, &["signals", "--datastar"]);
        assert_eq!(found[0]["declared"][0]["signal_kind"], "unknown", "{ty}");
    }
}

#[test]
fn uses_of_ids() {
    let source = r##"
        fn f() -> Html {
            let help = js!{ @focus(#in-js) };
            html! {
                label for=#single {}
                p aria-describedby=(#first #second) {}
                p #{ "block" } id=(id::NAMED) {}
                p # "Quoted" {}
                (html! { p #nested {} })
                @match x { _ => p #in-arm {}, }
                @for x in y { @if a { p #a {} } @else if b { p #b {} } @else { p #c {} } }
                p #row-(1)-(2) {}
                p data-on:click=js!{
                    if #cond == $x { @f(#then) } else { @post(R, payload = { a: #data }) }
                } {}
            }
        }
    "##;
    let expected = [
        "Quoted",
        "a",
        "b",
        "c",
        "cond",
        "data",
        "first",
        "in-arm",
        "in-js",
        "nested",
        "row-(..)-(..)",
        "second",
        "single",
        "then",
    ];
    assert_eq!(uses("ids", source), owned(&expected.map(|name| (name, 1))));
}

#[test]
fn names_with_underscores_are_listed_as_they_render() {
    let source = "\
mod id { locksley::ids! { main_nav } }
fn f() -> Html {
    html! { nav.card__title.card--title #main_nav {} p.card__title {} }
}
";
    let expected = [("card--title", 1), ("card__title", 2)];
    assert_eq!(uses("classes", source), owned(&expected));
    assert_eq!(uses("ids", source), owned(&[("main_nav", 1)]));
}

#[test]
fn uses_of_signals_and_classes() {
    let source = r#"
        fn f() -> Html {
            html! {
                input data-bind=$bound;
                input data-bind:my-key;
                div data-indicator:busy data-signals:in_key=js!{ $a ? !$b : (c) } {}
                div data-signals:snake-key__case.snake=js!{ 1 } "data-ref:quoted" {}
                div data-class:active=js!{ $d } data-class:is-on__case.camel=js!{ $d } {}
                button.save[open]."a b" data-on:click=js!{ @get(R, signals = [$e, $f]); $g = $h.trim() } {}
                p data-custom="x" {}
                pre data-json-signals=js!{ include = [$i, $j], exclude = "k" } {}
            }
        }
    "#;
    let expected = [
        ("a", 1),
        ("b", 1),
        ("bound", 1),
        ("busy", 1),
        ("d", 2),
        ("e", 1),
        ("f", 1),
        ("g", 1),
        ("h", 1),
        ("i", 1),
        ("in_key", 1),
        ("j", 1),
        ("myKey", 1),
        ("quoted", 1),
        ("snake_key", 1),
    ];
    assert_eq!(uses("signals", source), owned(&expected));
    let expected = [("a", 1), ("active", 1), ("b", 1), ("isOn", 1), ("save", 1)];
    assert_eq!(uses("classes", source), owned(&expected));
    let names = uses("datastar", source);
    assert!(
        names.contains(&("data-ref:quoted".to_owned(), 1)),
        "{names:?}"
    );
    assert!(names.iter().all(|(name, _)| name != "data-custom"));
}

#[test]
fn one_name_in_two_places() {
    let source = "\
mod a { ids! { title, row-(i64) } #[derive(Signals)] struct A { open: bool } }
mod b { ids! { title, row-(Vec<u8>) } #[derive(Signals)] struct B { open: String } }
fn f() -> Html { html! { p #title {} p #row-(1) {} p data-show=js!{ $open } {} } }
";
    let dir = project(&[("a.rs", source)]);
    let (code, stdout, _) = list(&dir, &["ids", "signals", "--datastar"]);
    assert_eq!(code, 0);
    assert_eq!(
        without_note(&stdout),
        "\
id      row-(Vec<u8>)      1 use  declared ./a.rs:2:23
id      row-(i64)          1 use  declared ./a.rs:1:23
id      title              1 use  declared ./a.rs:1:16
signal  $open: Bool | Str  1 use  declared ./a.rs:1:65
"
    );
    let entries = entries(&dir, &["ids", "signals", "--datastar"]);
    assert_eq!(entries[2]["declared"].as_array().map(Vec::len), Some(2));
    assert_eq!(entries[3]["declared"][1]["struct"], "B");
}

#[test]
fn types_of_families_are_listed_as_written() {
    let source = "\
mod a { ids! { row-(Vec<u8>), cell-(
    // The column.
    i64) } }
mod b { ids! { row-(Vec< u8 >), tag-(Tag<\"a // b\">), url-(Tag<\"a  b\">),
    // Another column.
    key-(Vec<u8> /* bytes */) } }
";
    let entries = entries(&project(&[("a.rs", source)]), &["ids"]);
    let names: Vec<&Value> = entries.iter().map(|entry| &entry["name"]).collect();
    assert_eq!(
        names,
        [
            "cell-(i64)",
            "key-(Vec<u8>)",
            "row-(Vec<u8>)",
            "tag-(Tag<\"a // b\">)",
            "url-(Tag<\"a  b\">)",
        ]
    );
    assert_eq!(entries[2]["declared"].as_array().map(Vec::len), Some(2));
}

#[test]
fn without_datastar() {
    let dir = project(&[("declarations.rs", DECLARATIONS), ("views.rs", VIEWS)]);
    let kinds: Vec<Value> = entries(&dir, &[])
        .iter()
        .map(|entry| entry["kind"].clone())
        .collect();
    assert_eq!(kinds, ["class", "class", "id", "id"]);
    for kind in ["signals", "datastar"] {
        let (code, stdout, stderr) = list(&dir, &[kind]);
        assert_eq!((code, stdout.as_str()), (2, ""));
        assert!(stderr.contains("set `datastar = true`"), "{stderr}");
    }
    let (code, stdout, _) = list(&project(&[("a.rs", "")]), &[]);
    assert_eq!((code, stdout.as_str()), (0, ""));
    let dir = project(&[("a.rs", "fn f() { js!{ #a function() {} }; }")]);
    assert!(entries(&dir, &[]).is_empty());
    let (code, _, _) = list(&shop(), &["signals", "--no-datastar"]);
    assert_eq!(code, 2);
}

/// Errors that cannot hide a name of the kinds asked for do not matter.
#[test]
fn errors_elsewhere() {
    let source = "struct S {,} ids! { a, B } fn f() { html! { p.x {} } }";
    let dir = project(&[("a.rs", source)]);
    for (kind, expected) in [("classes", 0), ("ids", 2), ("signals", 2), ("datastar", 0)] {
        let (code, _, stderr) = list(&dir, &[kind, "--datastar"]);
        assert_eq!(code, expected, "{kind}: {stderr}");
        assert_eq!(
            stderr.lines().count(),
            usize::from(expected == 2),
            "{stderr}"
        );
    }
}

#[test]
fn a_type_on_several_lines() {
    let source = "#[derive(Signals)] struct S { a: Map<\n    B,\n    C,\n> }";
    let dir = project(&[("a.rs", source)]);
    let (_, stdout, _) = list(&dir, &["--datastar"]);
    assert_eq!(
        without_note(&stdout),
        "signal  $a: unknown (Map< B, C, >)  0 uses  declared ./a.rs:1:31\n"
    );
}

#[test]
fn positions_in_a_nested_template() {
    let source = "fn f() -> Html {\n    html! { p {\n (html! { p.a {} }) } }\n}";
    let found = entries(&project(&[("a.rs", source)]), &["classes"]);
    assert_eq!(
        found[0]["uses"],
        json!([{ "file": "./a.rs", "line": 3, "column": 12 }])
    );
}

#[test]
fn incomplete_lists() {
    let deep = format!(
        "fn f() -> Html {{ html! {{ p.a {{}} {}{} }} }}",
        "{".repeat(200),
        "}".repeat(200)
    );
    let template = "fn f() -> Html {\n    html! { p.a { @if } p.b {} }\n}";
    for (source, at, message) in [
        (template, "2:11", "has errors"),
        ("ids! { a, B }", "1:6", "has errors"),
        ("fn f() { js!{ $a + } }", "1:13", "has errors"),
        (
            "struct S {,} fn f() { html! { p.a {} } }",
            "1:1",
            "does not parse as Rust",
        ),
        (deep.as_str(), "1:24", "nested more than"),
        ("fn f() { \" }", "1:10", "lex"),
    ] {
        let dir = project(&[("a.rs", source), ("b.rs", "ids! { other }")]);
        let (code, stdout, stderr) = list(&dir, &["--datastar"]);
        assert_eq!(code, 2, "{source}");
        assert!(stdout.contains("other"), "{source}: {stdout}");
        assert!(stderr.contains(message), "{source}: {stderr}");
        assert!(
            stderr.contains(&format!("a.rs:{at}: ")),
            "{source}: {stderr}"
        );
    }
}

#[test]
fn positions_after_a_byte_order_mark() {
    let dir = project(&[(
        "a.rs",
        "\u{feff}fn f() -> Html { html! { p.a { \"ü\" } p.b {} } }",
    )]);
    let columns: Vec<Value> = entries(&dir, &["classes"])
        .iter()
        .map(|entry| entry["uses"][0]["column"].clone())
        .collect();
    assert_eq!(columns, [27, 39]);
}

/// The bare `html!` inside is Maud's, by the `use` of the file.
#[test]
fn a_nested_template_of_maud_is_left_out() {
    let inside = "locksley::html! { p.a { (html! { p.b {} }) (locksley::html! { p.c {} }) } }";
    let source = format!("use maud::html;\nfn f() {{ {inside} }}\n");
    assert_eq!(uses("classes", &source), owned(&[("a", 1), ("c", 1)]));
}

#[test]
fn templates_of_maud_are_left_out() {
    let source = "use maud::html; fn f() -> Markup { html! { p.a {} } }";
    assert!(entries(&project(&[("a.rs", source)]), &[]).is_empty());
}

#[test]
fn arguments() {
    let dir = project(&[
        ("ids/a.rs", "fn f() -> Html { html! { p.in-ids #x {} } }"),
        ("b.rs", "fn f() -> Html { html! { p.outside {} } }"),
    ]);
    let names = |args: &[&str]| -> Vec<Value> {
        entries(&dir, args)
            .iter()
            .map(|entry| entry["name"].clone())
            .collect()
    };
    assert_eq!(names(&["ids"]), ["x"]);
    assert_eq!(names(&["./ids"]), ["in-ids", "x"]);
    assert_eq!(names(&["classes", "ids", "./ids"]), ["in-ids", "x"]);
    for args in [
        &["--json"][..],
        &["--format", "yaml"],
        &["--config", "none.toml"],
    ] {
        let (code, stdout, stderr) = list(&dir, args);
        assert_eq!((code, stdout.as_str()), (2, ""), "{args:?}");
        assert!(stderr.contains("list --help"), "{stderr}");
    }
    let (code, stdout, _) = list(&dir, &["--help"]);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("usage: locksley list"));
}
