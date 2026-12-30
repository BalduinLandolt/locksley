//! The lints on templates, `js!` and `ids!` (`locksley_syntax::lint`) and the suppression
//! comments. The lints on Rust items are tested in `cli/tests/check.rs`.

use locksley_syntax::{
    check::{CheckOptions, check},
    ids::parse_ids,
    js,
    lint::{Finding, Input, REGISTRY, Scope, lint, lint_ids, lint_js, suppressions},
    parse_str,
};
use syn::parse_quote;

const PLAIN: CheckOptions = CheckOptions { datastar: false };
const DATASTAR: CheckOptions = CheckOptions { datastar: true };

fn findings_in(source: &str, options: CheckOptions, scope: &Scope) -> Vec<Finding> {
    let parsed = parse_str(source).expect("test input lexes");
    assert!(
        parsed.diagnostics.is_empty(),
        "parse errors in {source:?}: {:?}",
        parsed.diagnostics
    );
    lint(source, &parsed.template, &options, scope)
}

/// The findings of `lint` in a template, with the feature `datastar`.
#[track_caller]
fn of(name: &str, source: &str) -> Vec<Finding> {
    assert!(REGISTRY.iter().any(|lint| lint.name == name), "{name}");
    findings_in(source, DATASTAR, &Scope::default())
        .into_iter()
        .filter(|finding| finding.lint == name)
        .collect()
}

/// Asserts that the lint reports each `(source, text it is about)`, once.
#[track_caller]
fn fires(name: &str, cases: &[(&str, &str)]) {
    for (source, about) in cases {
        let found = of(name, source);
        assert_eq!(found.len(), 1, "{source:?}: {found:?}");
        assert_eq!(&source[found[0].range.clone()], *about, "{source:?}");
    }
}

#[track_caller]
fn silent(name: &str, sources: &[&str]) {
    for source in sources {
        let found = of(name, source);
        assert!(found.is_empty(), "{source:?}: {found:?}");
    }
}

/// The source with the fix of its only finding of `name` applied.
#[track_caller]
fn fixed(name: &str, source: &str) -> Option<String> {
    let found = of(name, source);
    assert_eq!(found.len(), 1, "{source:?}: {found:?}");
    let fix = found[0].fix.clone()?;
    let mut text = source.to_owned();
    text.replace_range(fix.range, &fix.replacement);
    parse_str(&text).expect("the fixed source lexes");
    Some(text)
}

/// The names of the lints that report something in a template around which `signature` is
/// the function.
fn in_function(signature: &syn::Signature, source: &str) -> Vec<&'static str> {
    findings_in(source, DATASTAR, &Scope::of_function(signature))
        .into_iter()
        .map(|finding| finding.lint)
        .collect()
}

#[test]
fn registry_examples() {
    for entry in REGISTRY {
        let example = &entry.example;
        let run = |source: &str| -> Vec<Finding> {
            match example.input {
                Input::Datastar => findings_in(source, DATASTAR, &Scope::default()),
                Input::Plain => findings_in(source, PLAIN, &Scope::default()),
                Input::Ids => {
                    let (entries, errors) = parse_ids(source.parse().expect("lexes"));
                    assert!(errors.is_empty(), "{source:?}: {errors:?}");
                    lint_ids(&entries)
                }
                Input::File => suppressions(source, source.parse().expect("lexes")).findings,
            }
        };
        let wrong = run(example.wrong);
        let finding = wrong.iter().find(|finding| finding.lint == entry.name);
        // `cli/tests/check.rs` tests the others.
        assert_eq!(finding.is_some(), !entry.cli_only, "{}", entry.name);
        if let Some(finding) = finding {
            assert_eq!(finding.fix.is_some(), entry.fixable, "{}", entry.name);
        }
        let right = run(example.right);
        assert!(right.is_empty(), "{}: {right:?}", entry.name);
    }
}

/// The text of each finding, its message, and the source with its fix.
fn canonical(source: &str) -> Vec<(&'static str, String, Option<String>)> {
    findings_in(source, PLAIN, &Scope::default())
        .into_iter()
        .map(|finding| {
            let fixed = finding.fix.map(|fix| {
                let mut text = source.to_owned();
                text.replace_range(fix.range, &fix.replacement);
                let parsed = parse_str(&text).expect("the fixed source lexes");
                let errors = check(&parsed.template, &PLAIN);
                assert!(errors.is_empty(), "{text:?}: {errors:?}");
                let again = findings_in(&text, PLAIN, &Scope::default());
                assert!(
                    again.iter().all(|other| other.lint != finding.lint),
                    "{text:?}: {again:?}"
                );
                text
            });
            (finding.lint, finding.message, fixed)
        })
        .collect()
}

/// Asserts the one finding of each `(source, message, fixed source)`.
#[track_caller]
fn assert_canonical(name: &str, cases: &[(&str, &str, Option<&str>)]) {
    for (source, message, fixed) in cases {
        let found = canonical(source);
        let expected = (name, (*message).to_owned(), fixed.map(str::to_owned));
        assert_eq!(found, [expected], "{source}");
    }
}

#[test]
fn constant_splice() {
    assert_canonical(
        "constant_splice",
        &[
            (
                "div.(class::LIST_PANE)[on] {}",
                "write `.list-pane` instead of `.(class::LIST_PANE)`",
                Some("div.list-pane[on] {}"),
            ),
            (
                "input #(id::NEW_TITLE).a;",
                "write `#new-title` instead of `#(id::NEW_TITLE)`",
                Some("input #new-title.a;"),
            ),
            (
                "label for=(id::NEW_TITLE) {}",
                "write `for=#new-title` instead of `for=(id::NEW_TITLE)`",
                Some("label for=#new-title {}"),
            ),
            (
                "label for=#(id::X) {}",
                "write `for=#x` instead of `for=#(id::X)`",
                Some("label for=#x {}"),
            ),
            (
                "p aria-labelledby=(#a #(id::X)) {}",
                "write `#x` instead of `#(id::X)`",
                Some("p aria-labelledby=(#a #x) {}"),
            ),
            // One finding, not a list of one too.
            (
                "p aria-labelledby=(#(id::X)) {}",
                "write `aria-labelledby=#x` instead of `aria-labelledby=(#(id::X))`",
                Some("p aria-labelledby=#x {}"),
            ),
            (
                "p id=(id::X) title=\"y\" {}",
                "write `#x` instead of `id=(id::X)`",
                Some("p #x title=\"y\" {}"),
            ),
            (
                "p class=(class::X) {}",
                "write `.x` instead of `class=(class::X)`",
                Some("p .x {}"),
            ),
            // The literal would be misplaced, or merge with another class.
            (
                "p title=\"y\" id=(id::X) {}",
                "write `#x` instead of `id=(id::X)`",
                None,
            ),
            (
                "p.a class=(class::X) {}",
                "write `.x` instead of `class=(class::X)`",
                None,
            ),
            (
                "p.a id=(id::X) {}",
                "write `#x` instead of `id=(id::X)`",
                Some("p.a #x {}"),
            ),
            // `(#x #x)` is an error.
            (
                "p aria-labelledby=(#x #(id::X)) {}",
                "write `#x` instead of `#(id::X)`",
                None,
            ),
            (
                "p.(class::X\n) {}",
                "write `.x` instead of `.(class::X )`",
                Some("p.x {}"),
            ),
            (
                "p.(/* why */ class::X) {}",
                "write `.x` instead of `.(/* why */ class::X)`",
                None,
            ),
        ],
    );
    silent(
        "constant_splice",
        &[
            "div.(styles::LIST_PANE) {}",
            "div.(class::List_Pane) {}",
            // `.x-2e` does not lex.
            "div.(class::X_2E) {}",
            "p title=(class::X) {}",
            r#"p "id"=(id::X) {}"#,
            "p data-on:click=js!{ @focus(#(id::X)) } {}",
        ],
    );
}

/// The literal form names the `class` and `id` modules in scope, so another module's constant
/// has none.
#[test]
fn a_constant_of_another_module_is_not_reported() {
    for source in [
        "p #(crate::admin::id::PANEL) {}",
        "p #(::app::id::PANEL) {}",
        "p id=(admin::id::PANEL) {}",
        "p.(theme::class::PANEL) {}",
        "p.(if a { theme::class::A } else { theme::class::B }) {}",
        "@let kind = theme::class::A; p.(kind) {}",
        "p #(admin::id::book__(7)) {}",
        "p #(admin::id!{book-(7)}) {}",
        "label for=(admin::id::PANEL) {}",
        "p aria-labelledby=(#a #(admin::id::A)) {}",
    ] {
        let found = findings_in(source, CheckOptions::default(), &Scope::default());
        assert!(found.is_empty(), "{source}: {found:?}");
    }
    // The other lints of a spelling stay: these have a form without the list.
    assert_eq!(
        canonical("label for=#(admin::id::PANEL) {}"),
        [(
            "spliced_id_reference",
            "write `for=(admin::id::PANEL)` for a single spliced id".to_owned(),
            Some("label for=(admin::id::PANEL) {}".to_owned())
        )]
    );
}

#[test]
fn family_splice() {
    assert_canonical(
        "family_splice",
        &[
            (
                "div #(id::task__(7)) {}",
                "write `#task-(7)` instead of `#(id::task__(7))`",
                Some("div #task-(7) {}"),
            ),
            (
                "div #(id::row____(level.key(), task /* t */)) {}",
                "write `#row-(level.key())-(task)` instead of \
                 `#(id::row____(level.key(), task /* t */))`",
                None,
            ),
            (
                "label for=(id::user___access(user)) {}",
                "write `for=#user-(user)-access` instead of `for=(id::user___access(user))`",
                Some("label for=#user-(user)-access {}"),
            ),
            (
                "p aria-labelledby=(#a #(id::task__(1))) {}",
                "write `#task-(1)` instead of `#(id::task__(1))`",
                Some("p aria-labelledby=(#a #task-(1)) {}"),
            ),
            (
                "p aria-labelledby=(#(id::task__(1))) {}",
                "write `aria-labelledby=#task-(1)` instead of \
                 `aria-labelledby=(#(id::task__(1)))`",
                Some("p aria-labelledby=#task-(1) {}"),
            ),
            (
                "div #(id!{ task-(7) }) {}",
                "write `#task-(7)` instead of `#(id!{ task-(7) })`",
                Some("div #task-(7) {}"),
            ),
            (
                "div id=(locksley::id!(task-(7))) {}",
                "write `#task-(7)` instead of `id=(locksley::id!(task-(7)))`",
                Some("div #task-(7) {}"),
            ),
            // The same id, whatever the spacing.
            (
                "p aria-labelledby=(#task-(a+b) #(id::task__(a + b))) {}",
                "write `#task-(a + b)` instead of `#(id::task__(a + b))`",
                None,
            ),
            // The comment would swallow the rest of the line.
            (
                "div #(id!{task-(7) // c\n}) title=\"x\" {}",
                "write `#task-(7) // c` instead of `#(id!{task-(7) // c })`",
                None,
            ),
        ],
    );
    silent(
        "family_splice",
        &[
            "div #(id::task__(1, 2)) {}",
            "div #(id::notafamily(1)) {}",
            "div #(id::TASK__(1)) {}",
            "div #(other::task__(1)) {}",
            "div #(id!{page-title}) {}",
            // Too many holes for a literal, too.
            "div #(id!{a-(b)-(c)-(d)-(e)-(f)}) {}",
        ],
    );
}

#[test]
fn id_list_of_one() {
    assert_canonical(
        "id_list_of_one",
        &[
            (
                "p aria-labelledby=(#a) {}",
                "a single id is written without a list: `aria-labelledby=#a`",
                Some("p aria-labelledby=#a {}"),
            ),
            (
                r#"label for=(# "A") {}"#,
                r#"a single id is written without a list: `for=# "A"`"#,
                Some(r#"label for=# "A" {}"#),
            ),
            (
                r#"label for=(# "A")title="x" {}"#,
                r#"a single id is written without a list: `for=# "A"`"#,
                Some(r#"label for=# "A" title="x" {}"#),
            ),
            (
                "label for=(#task-(1)) {}",
                "a single id is written without a list: `for=#task-(1)`",
                Some("label for=#task-(1) {}"),
            ),
            (
                "p aria-labelledby=(#(row.id)) {}",
                "a single id is written without a list: `aria-labelledby=(row.id)`",
                Some("p aria-labelledby=(row.id) {}"),
            ),
        ],
    );
    silent(
        "id_list_of_one",
        // The second is a compile error in every form.
        &["p aria-labelledby=(#a #b) {}", "p title=(#a) {}"],
    );
}

#[test]
fn spliced_id_reference() {
    assert_canonical(
        "spliced_id_reference",
        &[
            (
                "label for=#( row.id ) {}",
                "write `for=( row.id )` for a single spliced id",
                Some("label for=( row.id ) {}"),
            ),
            // `(#` starts a list of ids, and a doc comment is a `#` token.
            (
                "label for=#(/** d */ row) {}",
                "write `for=(/** d */ row)` for a single spliced id",
                None,
            ),
            (
                "label for=#(#[allow(unused)] row) {}",
                "write `for=(#[allow(unused)] row)` for a single spliced id",
                None,
            ),
        ],
    );
    silent(
        "spliced_id_reference",
        &[
            "label for=(x) {}",
            "p #(x) {}",
            "p aria-labelledby=(#a #(x)) {}",
        ],
    );
}

#[test]
fn quoted_checkable_name() {
    let name = "quoted_checkable_name";
    fires(
        name,
        &[
            (r#"div."panel" {}"#, r#""panel""#),
            (r#"p # "books" {}"#, r#""books""#),
            (r#"label for=# "x" {}"#, r#""x""#),
            (r#"p aria-labelledby=(#a # "b") {}"#, r#""b""#),
            (r#"p data-on:click=js!{ @focus(# "x") } {}"#, r#""x""#),
            (
                r#"p data-on:click=js!{ @post(Save, form = # "f") } {}"#,
                r#""f""#,
            ),
            (
                r#"p data-show=js!{ $a ? $b == 1 : @is(# "x") } {}"#,
                r#""x""#,
            ),
        ],
    );
    silent(
        name,
        &[
            r#"div."md:flex"."Big"."_b"."2col"."col-2__element" {}"#,
            r#"div."x-2e" {}"#,
            r#"p # "Legacy" {}"#,
            r#"p "title"="panel" {}"#,
            "div.panel #books {}",
        ],
    );
}

#[test]
fn quoted_checkable_name_fixes() {
    let name = "quoted_checkable_name";
    for (source, expected) in [
        (r#"div."panel"[on] {}"#, "div.panel[on] {}"),
        (r#"div."card__title" {}"#, "div.card__title {}"),
        (r##"div # "main_nav" {}"##, "div #main_nav {}"),
        (r#"p # "books" {}"#, "p #books {}"),
        (r#"label for=# "x" {}"#, "label for=#x {}"),
        // Without the space these would not lex, or read as one name.
        (r##"div."panel"#(x) {}"##, "div.panel #(x) {}"),
        (r#"div."panel".b {}"#, "div.panel.b {}"),
        // `1.` before a quote or a bracket is a float.
        (r#"div."mt-1"."md:flex" {}"#, r#"div.mt-1 ."md:flex" {}"#),
        (r#"div."mt-1".(x) {}"#, "div.mt-1 .(x) {}"),
        (r#"div."mt-1".b {}"#, "div.mt-1.b {}"),
        (r#"p # "a-1"."md:flex" {}"#, r#"p #a-1 ."md:flex" {}"#),
        (
            r#"p data-on:click=js!{ @focus(# "x") } {}"#,
            "p data-on:click=js!{ @focus(#x) } {}",
        ),
    ] {
        assert_eq!(fixed(name, source).as_deref(), Some(expected));
    }
    assert_eq!(fixed(name, "p # /* why */ \"books\" {}"), None);
}

#[test]
fn quoted_datastar_name() {
    let name = "quoted_datastar_name";
    fires(
        name,
        &[
            (
                r#"button "data-on:click"=js!{ $a = 1 } {}"#,
                r#""data-on:click""#,
            ),
            (r#"button "data-on:click"=(save) {}"#, r#""data-on:click""#),
            (r#"button "data-On:Click"=(save) {}"#, r#""data-On:Click""#),
            (r#"div "data-ignore" {}"#, r#""data-ignore""#),
            (r#"input "data-bind"=$title;"#, r#""data-bind""#),
            (r#"html "data-nonce"=(nonce) {}"#, r#""data-nonce""#),
        ],
    );
    silent(
        name,
        &[
            // Not Datastar's, also near misses.
            r#"p "data-test"="x" "data-theme"=(theme) "data-onn:click"=(x) {}"#,
            // The quotes are the way out of an error.
            r#"button "data-on:click"="save()" {}"#,
            r#"a "data-attr:href"=js!{ $url } {}"#,
            r#"a "data-bind:url__prop.href" {}"#,
            r#"body "data-nonce"=(nonce) {}"#,
            r#"div "data-on:interval"=(x) {}"#,
            r#"div "data-show"=js!{ $a; $b } {}"#,
            r#"animate attributeName="href" "data-attr:values"=js!{ $urls } {}"#,
            r#"button data-on:click=(save) {}"#,
            // `2e` is a malformed number without the quotes.
            r#"div "data-indicator:busy.2e" {}"#,
            r#"input "data-bind:x-2e";"#,
            r#"input "data-bind:item-2__event.input";"#,
        ],
    );
    let plain = findings_in(r#"div "data-ignore" {}"#, PLAIN, &Scope::default());
    assert!(plain.is_empty(), "{plain:?}");
}

#[test]
fn quoted_datastar_name_fixes() {
    let name = "quoted_datastar_name";
    for (source, expected) in [
        (
            r#"button.a "data-on:click"=js!{ $a = 1 } {}"#,
            Some("button.a data-on:click=js!{ $a = 1 } {}"),
        ),
        (
            r#"input "data-bind"=$title;"#,
            Some("input data-bind=$title;"),
        ),
        (r#"div "data-ignore" {}"#, Some("div data-ignore {}")),
        // The value may not have the attribute's trait; the author may mean the case.
        (r#"button "data-on:click"=(save) {}"#, None),
        (r#"div "data-Ignore" {}"#, None),
    ] {
        assert_eq!(fixed(name, source).as_deref(), expected, "{source}");
    }
}

#[test]
fn quoted_id_with_space() {
    let name = "quoted_id_with_space";
    fires(
        name,
        &[
            (r#"p # "a b" {}"#, r#""a b""#),
            (r#"p aria-labelledby=# "a b" {}"#, r#""a b""#),
            (r#"p data-on:click=js!{ @focus(# "a b") } {}"#, r#""a b""#),
        ],
    );
    silent(name, &[r#"p # "A-b" {}"#, r#"p."a b" {}"#]);
    let found = of(name, r#"p # " a" {}"#);
    assert_eq!(found[0].help, ["leave out the space"]);
    let found = of(name, r#"p aria-labelledby=# "a B" {}"#);
    assert!(
        found[0].help[0].contains(r##"`aria-labelledby=(#a # "B")`"##),
        "{found:?}"
    );
}

#[test]
fn constant_in_class_splice() {
    let name = "constant_in_class_splice";
    fires(
        name,
        &[
            (
                "p.(if a { class::A } else { class::B }) {}",
                "(if a { class::A } else { class::B })",
            ),
            (
                "p.(match a { 1 => class::A, 2 => { class::B } _ => unreachable!() }) {}",
                "(match a { 1 => class::A, 2 => { class::B } _ => unreachable!() })",
            ),
            (
                "p class=(if a { class::A } else if b { class::B } else { class::C }) {}",
                "class=(if a { class::A } else if b { class::B } else { class::C })",
            ),
            (
                "p #(if a { id::A } else { id::B }) {}",
                "#(if a { id::A } else { id::B })",
            ),
            (
                "p id=(if a { id::A } else { id::B }) {}",
                "id=(if a { id::A } else { id::B })",
            ),
        ],
    );
    silent(
        name,
        &[
            r#"p.(if a { class::A } else { "x" }) {}"#,
            "p.(if a { class::A } else { other }) {}",
            "p.(kind.class()) {}",
            "p title=(if a { class::A } else { class::B }) {}",
        ],
    );
    let help = |source: &str| of(name, source)[0].help[0].clone();
    assert_eq!(
        help("p.(if row.open { class::IS_OPEN } else { class::CLOSED }) {}"),
        "toggle the literal classes: `.is-open[row.open].closed[!row.open]`"
    );
    assert_eq!(
        help("p.(if x { class::COL_2··ELEMENT } else { class::CARD··SHUT }) {}"),
        "toggle the literal classes: `.(class::COL_2··ELEMENT)[x].card__shut[!x]`"
    );
    assert!(help("p.(if a == b { class::A } else { class::B }) {}").contains(".b[!(a == b)]"));
    assert!(help("p.(if let Some(_) = a { class::A } else { class::B }) {}").contains("state =="));
    assert!(help("p.(if a { class::X_2E } else { class::B }) {}").contains(".(class::X_2E)[a].b"));
    assert!(
        help("p.(if a { if b { class::A } else { class::B } } else { panic!() }) {}")
            .contains("state ==")
    );
}

#[test]
fn class_alias() {
    let name = "class_alias";
    fires(
        name,
        &[
            ("@let kind = class::A; p.(kind) {}", "(kind)"),
            (
                "@let kind = if a { class::A } else { class::B }; p class=(kind) {}",
                "class=(kind)",
            ),
            (
                "@let (kind, n) = match a { 1 => (class::A, 1), _ => (class::B, 2) }; p.(kind) {}",
                "(kind)",
            ),
            ("@let target = id::A; p #(target) {}", "#(target)"),
        ],
    );
    silent(
        name,
        &[
            "p.(kind) {}",
            "@let kind = class::A; p { @let kind = other(); p.(kind) {} }",
            "@let kind = class::A; @for kind in kinds { p.(kind) {} }",
            "p { @let kind = class::A; } p.(kind) {}",
            "@let (n, kind) = match a { 1 => (1, class::A), _ => (2, other) }; p.(kind) {}",
        ],
    );
    let parameter = parse_quote!(fn row(kind: &'static str));
    assert!(in_function(&parameter, "p.(kind) {}").is_empty());
}

#[test]
fn constant_id_new() {
    let name = "constant_id_new";
    fires(
        name,
        &[
            (r#"p #(Id::new("a")) {}"#, r#"#(Id::new("a"))"#),
            (
                r#"p id=(locksley::Id::new("a")) {}"#,
                r#"id=(locksley::Id::new("a"))"#,
            ),
            (r#"label for=(Id::new("a")) {}"#, r#"(Id::new("a"))"#),
            (r#"p headers=(#b #(Id::new("a"))) {}"#, r#"#(Id::new("a"))"#),
            (
                r#"p data-on:click=js!{ @focus(#(Id::new("a"))) } {}"#,
                r#"#(Id::new("a"))"#,
            ),
        ],
    );
    silent(
        name,
        &["p #(Id::new(&name)) {}", r#"p title=(Id::new("a")) {}"#],
    );
    silent("id_from_string", &[r#"p #(Id::new("a")) {}"#]);
}

#[test]
fn id_from_string() {
    let name = "id_from_string";
    fires(
        name,
        &[
            (r#"p #(format!("a-{x}")) {}"#, r#"#(format!("a-{x}"))"#),
            (r#"p #("a") {}"#, r#"#("a")"#),
            ("p #(x.to_string()) {}", "#(x.to_string())"),
            ("p id=(x.to_string()) {}", "id=(x.to_string())"),
            (r#"p #{ "a-" (x) } {}"#, r#"#{ "a-" (x) }"#),
            (r#"@let row = format!("row-{x}"); p #(&row) {}"#, "#(&row)"),
            (
                r#"p data-on:click=js!{ @focus(#(format!("a-{x}"))) } {}"#,
                r#"#(format!("a-{x}"))"#,
            ),
        ],
    );
    silent(
        name,
        &[
            "p #(row_id) {}",
            "p #{ (row_id) } {}",
            "p #(row.id()) {}",
            r#"p title=(format!("a-{x}")) {}"#,
        ],
    );
    let function = parse_quote!(fn row(name: &str, id: Id<'_>));
    assert_eq!(in_function(&function, "p #(name) {}"), [name]);
    assert!(in_function(&function, "p #(id) {}").is_empty());
    // A pattern binds another value to the name.
    for source in [
        "@let name = match parse(name) { Ok(name) => name, Err(_) => return }; p #(name) {}",
        "@match parse(name) { Ok(name) if name.ok() => p #(name) {} _ => {} }",
        "@let name = match parse(name) { Ok(name) if ok => name, _ => return }; p #(name) {}",
        "@let name = if let Some(name) = find(name) { name } else { return }; p #(name) {}",
        "@let (name, n) = match parse(name) { Ok(name) => (name, 1), Err(_) => return }; p #(name) {}",
    ] {
        assert!(in_function(&function, source).is_empty(), "{source}");
    }
    // The name is an `Id` where it is used.
    assert!(in_function(&function, "@let name = Id::new(name); p #(name) {}").is_empty());
}

#[test]
fn id_from_loop_index() {
    let name = "id_from_loop_index";
    fires(
        name,
        &[
            (
                "@for (i, x) in xs.iter().enumerate() { p #row-(i) {} }",
                "#row-(i)",
            ),
            (
                "@for (n, x) in xs.iter().enumerate().skip(1) { p #(row(n + 1)) {} }",
                "#(row(n + 1))",
            ),
            (
                r#"@for (i, x) in xs.iter().enumerate() { p #(Id::new(&format!("row-{i}"))) {} }"#,
                r#"#(Id::new(&format!("row-{i}")))"#,
            ),
            (
                "@for (i, x) in xs.iter().enumerate() { @for (j, y) in x.iter().enumerate() { p #cell-(i)-(j) {} } }",
                "#cell-(i)-(j)",
            ),
            (
                "@for (i, x) in xs.iter().enumerate() { p #(row(Row { id: i })) {} }",
                "#(row(Row { id: i }))",
            ),
            (
                "@for (i, x) in xs.iter().enumerate() { p #(row(Row { i })) {} }",
                "#(row(Row { i }))",
            ),
            (
                "@for (i, &(ref a, b)) in xs.iter().enumerate() { @if b { p id=(row(i)) {} } }",
                "id=(row(i))",
            ),
        ],
    );
    silent(
        name,
        &[
            "@for (i, x) in xs.iter().enumerate() { p #row-(x.id) title=(i) {} }",
            "@for (i, x) in xs.iter().enumerate() { p #row-(x.i) {} }",
            "@for (i, x) in xs.iter().enumerate() { p #row-(index) {} }",
            "@for (i, x) in xs.iter().enumerate() { @for i in &x.items { p #row-(i) {} } }",
            "@for (i, x) in xs.iter().enumerate() { @let i = x.id; p #row-(i) {} }",
            "@for (i, x) in pairs { p #row-(i) {} }",
            "@for (i, x) in xs.iter().enumerate() { p #(row(Row { i: x.id })) {} }",
            "@for (i, x) in xs.iter().enumerate() { p #book-(ids[i]) {} }",
            "@for (id, x) in xs.iter().enumerate() { p #(id::row_(x.id)) {} }",
            r#"@for (i, x) in xs.iter().enumerate() { p #(Id::new(&format!("{{i}}-{}", x.id))) {} }"#,
            r#"@for (i, x) in xs.iter().enumerate() { p #(Id::new(&format!("r-{i}", i = x.id))) {} }"#,
            "@for (i, x) in xs.iter().enumerate() { p #(row(xs.iter().map(|i| i.id).sum())) {} }",
            "@for (id, n) in xs.iter().enumerate().map(|(n, x)| (x.id, n)) { p #row-(id) {} }",
            "@for (a, b) in xs.iter().enumerate().zip(ys) { p #row-(a.1.id) {} }",
            "@for (i, x) in xs.map(|x| x.iter().enumerate()) { p #row-(i) {} }",
        ],
    );
}

#[test]
fn polling() {
    let name = "polling";
    let source =
        "div data-on-interval__duration.60s=js!{ if $a { @get(Stock, signals = none) } } {}";
    let query = "div data-on-interval=js!{ @query(Stock) } {}";
    fires(
        name,
        &[
            (source, &source[4..source.len() - 3]),
            (query, &query[4..query.len() - 3]),
        ],
    );
    silent(
        name,
        &[
            "div data-on-interval=js!{ $n = 1 } {}",
            "div data-on-interval=js!{ @post(Stock) } {}",
            "div data-on-interval=js!{ @tick() } {}",
            "div data-on-interval=(poll) {}",
            "div data-on:click=js!{ @get(Stock, signals = none) } {}",
        ],
    );
}

#[test]
fn client_routing() {
    let name = "client_routing";
    fires(
        name,
        &[
            (r##"a href="#" data-on:click=(open) {}"##, r##"href="#""##),
            (
                r##"a data-on:click__prevent=(open) href="#" {}"##,
                r##"href="#""##,
            ),
        ],
    );
    silent(
        name,
        &[
            r##"a href="#" {}"##,
            r##"a href="#top" data-on:click=(open) {}"##,
            r#"a href="/x" data-on:click=(open) {}"#,
            r##"a href="#" data-on:keydown=(open) {}"##,
            r##"a href="#" { b data-on:click=(open) {} }"##,
        ],
    );
}

#[test]
fn spaced_dot_in_name() {
    let source = "div data-ignore__self .card-x title=\"y\" {}";
    let found = findings_in(source, PLAIN, &Scope::default());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].lint, "spaced_dot_in_name");
    assert_eq!(found[0].range, 22..23);
    assert_eq!(
        found[0].help,
        [
            "if it is a class, write it before the attributes: `.card-x data-ignore__self`",
            "if it is part of the name, write it without the space: `data-ignore__self.card-x`",
        ]
    );
    let quoted = findings_in(
        "div data-ignore__self .\"md:flex\" {}",
        PLAIN,
        &Scope::default(),
    );
    assert!(
        quoted[0].help[0].contains(r#"`."md:flex" data-"#),
        "{quoted:?}"
    );
    let glued = findings_in("div data-ignore__self.card {}", PLAIN, &Scope::default());
    assert!(glued.is_empty(), "{glued:?}");
    silent("spaced_dot_in_name", &["div data-indicator:busy .card {}"]);
}

#[test]
fn data_show_without_hidden() {
    let name = "data_show_without_hidden";
    fires(name, &[("p data-show=js!{ $a } {}", "data-show=js!{ $a }")]);
    silent(
        name,
        &[
            r#"p style="display:none" data-show=js!{ $a } {}"#,
            "p data-show=js!{ $a } style=[hidden()] {}",
            "p {}",
        ],
    );
}

#[test]
fn empty_signal_filter() {
    let name = "empty_signal_filter";
    fires(
        name,
        &[
            ("p data-json-signals=js!{ include = [] } {}", "include = []"),
            (
                "p data-json-signals=js!{ include = [$a], exclude = \"\" } {}",
                "exclude = \"\"",
            ),
            (
                "p data-on-signal-patch=(a) data-on-signal-patch-filter=js!{ include = [] } {}",
                "include = []",
            ),
        ],
    );
    silent(
        name,
        &[
            "p data-json-signals=js!{ include = [$a], exclude = [] } {}",
            "p data-json-signals=js!{ include = \"\", exclude = \"a\" } {}",
            "p data-json-signals=js!{ exclude = (pattern) } {}",
        ],
    );
}

#[test]
fn signal_patch_filter_alone() {
    let name = "signal_patch_filter_alone";
    fires(
        name,
        &[
            (
                "p data-on-signal-patch-filter=(f) {}",
                "data-on-signal-patch-filter=(f)",
            ),
            (
                "div data-on-signal-patch=(a) { p data-on-signal-patch-filter=[f] {} }",
                "data-on-signal-patch-filter=[f]",
            ),
        ],
    );
    silent(
        name,
        &[
            "p data-on-signal-patch-filter=(f) data-on-signal-patch__debounce.500ms=(a) {}",
            r#"p "data-on-signal-patch"=(a) data-on-signal-patch-filter=(f) {}"#,
            "p data-on-signal-patch=[a] data-on-signal-patch-filter=[f] {}",
            "p data-on-signal-patch=(a) {}",
            "pre data-json-signals=(f) {}",
        ],
    );
}

#[test]
fn inline_handler() {
    let name = "inline_handler";
    fires(
        name,
        &[(r#"button onclick="go()" {}"#, r#"onclick="go()""#)],
    );
    silent(
        name,
        &[r#"button "onclick"=(go) {}"#, r#"button title="go()" {}"#],
    );
}

#[test]
fn url_from_string() {
    let name = "url_from_string";
    fires(
        name,
        &[
            (
                r#"a href=(format!("/b/{x}")) {}"#,
                r#"href=(format!("/b/{x}"))"#,
            ),
            (r#"a href={ "/b/" (x) } {}"#, r#"href={ "/b/" (x) }"#),
            (r#"form action=("/b") {}"#, r#"action=("/b")"#),
            ("img src=(x.to_string());", "src=(x.to_string())"),
            (
                r#"a href=(if x { "/a" } else { "/b" }) {}"#,
                r#"href=(if x { "/a" } else { "/b" })"#,
            ),
        ],
    );
    silent(
        name,
        &[
            r#"a href="/b" {}"#,
            r#"a href={ "/b" "/c" } {}"#,
            r##"a href={ (BookPage { id }) "#reviews" } {}"##,
            r#"a href={ (page) "?page=" (n) } {}"#,
            r##"a href={ "#row-" (n) } {}"##,
            r#"a href=(format!("mailto:{email}")) {}"#,
            r#"@let url = format!("https://example.com/{x}"); a href=(url) {}"#,
            r#"@let base = "https://example.com"; a href={ (base) "/x" } {}"#,
            r#"a href=(format!("https://example.com/{x}").as_str()) {}"#,
            r#"a href=(String::from("https://example.com")) {}"#,
            "a href=(BookPage { id }) {}",
            "a href=(url) {}",
            r#"a "href"=(format!("/b/{x}")) {}"#,
            r#"a title=(format!("/b/{x}")) {}"#,
        ],
    );
    let function = parse_quote!(fn link(url: &str, page: BookPage));
    assert_eq!(in_function(&function, "a href=(url) {}"), [name]);
    assert!(in_function(&function, "a href=(page) {}").is_empty());
}

#[test]
fn script_style_splice() {
    let name = "script_style_splice";
    fires(
        name,
        &[
            (r#"script { "x = \"" (json(a)) "\"" }"#, "(json(a))"),
            (
                r#"script { "x = `" (locksley::json(&a)) }"#,
                "(locksley::json(&a))",
            ),
            (r#"script { (json(a)) "'" }"#, "(json(a))"),
            (r#"script { "x = /" (json(a)) "/g" }"#, "(json(a))"),
            ("script { (html! { (a) }) }", "(html! { (a) })"),
            (
                "style { (Html::from_already_escaped(a)) }",
                "(Html::from_already_escaped(a))",
            ),
            ("style { (Trusted(&user.css)) }", "(Trusted(&user.css))"),
            (
                r#"script { (Trusted(format!("{a}"))) }"#,
                r#"(Trusted(format!("{a}")))"#,
            ),
            (
                r#"script type="text/template" { (Trusted(CODE)) }"#,
                "(Trusted(CODE))",
            ),
            (
                r#"script type="text/template" { p { script {} } }"#,
                "script",
            ),
            ("style { style {} }", "style"),
            ("script { (x as f64) }", "(x as f64)"),
            ("script { (n * 0.5) }", "(n * 0.5)"),
            (r#"script { "a </" "script>" }"#, r#""script>""#),
            (
                r#"style { (Trusted("</")) (Trusted("style")) }"#,
                r#"(Trusted("style"))"#,
            ),
            (
                "script { @if a { (html! { \"x\" }) } }",
                "(html! { \"x\" })",
            ),
        ],
    );
    silent(
        name,
        &[
            r#"script { "x = " (json(a)) ";" }"#,
            r#"p { "\"" (json(a)) "\"" }"#,
            r#"script { "a / " (json(a)) " / b" }"#,
            r#"script type="text/template" { (html! { p { (a) } }) }"#,
            r#"script type="text/template" { (html! { (a) }) }"#,
            r#"script type="text/template" { (Html::from_already_escaped(a)) }"#,
            "style { (Trusted(&*CSS)) (Trusted(CSS.as_str())) }",
            "style { (Trusted(if dark { DARK } else { LIGHT })) }",
            r#"@let css = include_str!("a.css").trim(); style { (Trusted(css)) }"#,
            "style { (Trusted(CSS)) (Trusted(assets::CSS)) }",
            r#"script { (Trusted(include_str!("a.js"))) }"#,
            "script { (n) (1.5) (-0.5) (true) }",
            "script { \"a\" } style { \"b\" }",
            r#"script { "/* data */" (json(a)) "/* end */" }"#,
            r#"script { "x = a /" (json(n)) "// ratio" }"#,
            r#"script { "x = a /" (json(n)) "/ 2" }"#,
            r#"script type="text/template" { "<p title=\"" (json(a)) "\">" }"#,
            "svg { style { \"</\" \"style>\" } }",
        ],
    );
    let function = parse_quote!(fn chart(ratio: f64, count: u32));
    for source in [
        "script { (ratio) }",
        "script { @let r = ratio * 100.0; (r) }",
        "script { @match a { 1 => (ratio), _ => (count) } }",
    ] {
        assert_eq!(in_function(&function, source), [name], "{source}");
    }
    for source in [
        "script { (count) }",
        "script { @let ratio = (ratio * 100.0) as i64; (ratio) }",
        r#"script type="text/template" { (ratio) }"#,
    ] {
        assert!(in_function(&function, source).is_empty(), "{source}");
    }
}

#[test]
fn id_family_overlap() {
    let overlap = |source: &str| -> Vec<(String, String)> {
        let (entries, errors) = parse_ids(source.parse().expect("lexes"));
        assert!(errors.is_empty(), "{source:?}: {errors:?}");
        lint_ids(&entries)
            .into_iter()
            .map(|finding| (source[finding.range].to_owned(), finding.message))
            .collect()
    };
    let found = overlap("row-(&'static str), x, row-(i64)-(u8)");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "row-(i64)-(u8)");
    assert!(found[0].1.contains("`row-1-1`"), "{found:?}");
    assert_eq!(overlap("a-(&'static str)-b, a-(&'static str)").len(), 1);
    assert_eq!(overlap("a-(&'static str), a-link-(u8)").len(), 1);
    // The first is `a--1` or `a-1`, the second has two numbers.
    assert!(overlap("a-(i64), a-(i64)-(i64)").is_empty());
    assert!(overlap("a-(i64), a-(i64)-edit, b-(i64)").is_empty());
    assert!(overlap("a-(Key)-(i64), a-(&'static str)").is_empty());
}

#[test]
fn standalone_js() {
    let names = |source: &str| -> Vec<&'static str> {
        let parsed = js::parse_tokens(source.parse().expect("lexes"));
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        lint_js(source, &parsed.block, &Scope::default())
            .into_iter()
            .map(|finding| finding.lint)
            .collect()
    };
    assert_eq!(
        names(r#"if $a { @focus(# "x") }"#),
        ["quoted_checkable_name"]
    );
    assert_eq!(names("@focus(#(x.to_string()))"), ["id_from_string"]);
    assert!(names("@focus(#x)").is_empty());
}

/// The lints of the findings in `source` that no comment suppresses, and those about the
/// comments.
fn after_suppression(source: &str) -> Vec<&'static str> {
    let comments = suppressions(source, source.parse().expect("lexes"));
    findings_in(source, DATASTAR, &Scope::default())
        .into_iter()
        .filter(|finding| !comments.covers(finding))
        .chain(comments.findings.clone())
        .map(|finding| finding.lint)
        .collect()
}

#[test]
fn suppression_before_an_element_covers_its_head() {
    let allow = "// locksley: allow(quoted_checkable_name) from the legacy sheet\n";
    for source in [
        format!("{allow}p.\"a\" {{}}"),
        format!(
            "p {{\n    // other\n    {allow}    // more\n    p\n        .\"a\"\n        title=\"x\" {{}}\n}}"
        ),
        format!("p\n    {allow}    .\"a\" {{}}"),
        format!("{allow}.\"a\" {{}}"),
        format!("p data-on:click=js!{{\n    $a = 1;\n    {allow}    @focus(# \"x\")\n}} {{}}"),
        "// locksley: allow(polling, quoted_checkable_name) both\np.\"a\" {}".to_owned(),
    ] {
        assert!(after_suppression(&source).is_empty(), "{source}");
    }
}

#[test]
fn suppression_moves_with_a_misplaced_item() {
    let source = "p\n  title=\"x\"\n  // locksley: allow(quoted_checkable_name) from the legacy sheet\n  .\"a\" {}";
    assert!(after_suppression(source).is_empty());
    let parsed = parse_str(source).expect("lexes");
    let fix = check(&parsed.template, &PLAIN)[0]
        .fix
        .clone()
        .expect("a fix");
    let mut fixed = source.to_owned();
    fixed.replace_range(fix.range, &fix.replacement);
    assert!(after_suppression(&fixed).is_empty(), "{fixed}");
}

#[test]
fn suppression_covers_nothing_else() {
    let one = ["quoted_checkable_name"];
    let allow = "// locksley: allow(quoted_checkable_name) from the legacy sheet\n";
    assert_eq!(
        after_suppression(&format!("{allow}p {{ p.\"a\" {{}} }}")),
        one
    );
    assert_eq!(
        after_suppression(&format!("{allow}p {{}}\np.\"a\" {{}}")),
        one
    );
    assert_eq!(
        after_suppression(&format!("p\n    {allow}    .b\n    .\"a\" {{}}")),
        one
    );
    assert_eq!(
        after_suppression("// locksley: allow(polling) no stream\np.\"a\" {}"),
        one
    );
    assert_eq!(after_suppression(&format!("br; {allow}p.\"a\" {{}}")), one);
    let js = format!("p data-on:click=js!{{\n    {allow}    if $a {{ @focus(# \"x\") }}\n}} {{}}");
    assert_eq!(after_suppression(&js), one);
    // Block comments nest.
    let nested = format!("/* a /* b */\n{allow}*/ p.\"a\" {{}}");
    assert_eq!(after_suppression(&nested), one);
    assert_eq!(
        after_suppression(&format!("/*\n{allow}*/ p.\"a\" {{}}")),
        one
    );
}

#[test]
fn suppression_needs_a_reason() {
    for comment in [
        "// locksley: allow(quoted_checkable_name)",
        "// locksley: allow(quoted_checkable_name) -",
    ] {
        assert_eq!(
            after_suppression(&format!("{comment}\np.\"a\" {{}}")),
            ["quoted_checkable_name", "suppression_without_reason"]
        );
    }
}

#[test]
fn suppression_with_an_unknown_lint() {
    let findings = |source: &str| suppressions(source, source.parse().expect("lexes")).findings;
    let found = findings("// locksley: allow(poling) no stream\np {}");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].lint, "unknown_lint");
    assert_eq!(found[0].range, 0..36);
    assert_eq!(found[0].help, ["did you mean `polling`?"]);
    for source in [
        "// locksley: allow polling\np {}",
        "// locksley: deny(polling) x\np {}",
        "// locksley: allow(polling\np {}",
        "// locksley: allow() x\np {}",
    ] {
        let found = findings(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(found[0].lint, "unknown_lint", "{source}");
    }
    for prose in ["the template library (see the book)", "html!(..) is ours"] {
        assert!(findings(&format!("// locksley: {prose}\np {{}}")).is_empty());
    }
}

#[test]
fn a_long_sum_is_linted_in_linear_time() {
    let sum = vec!["a"; 60].join(" + ");
    silent("id_from_string", &[&format!("p #({sum}) {{}}")]);
}
