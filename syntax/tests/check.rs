//! The semantic pass (`locksley_syntax::check`): classes, ids and id references.

#[expect(dead_code, reason = "this test uses only `corpus_views`")]
#[path = "support/bodies.rs"]
mod bodies;

use bodies::corpus_views;
use locksley_syntax::{
    Diagnostic,
    check::{CheckOptions, check},
    parse_str,
};

/// Parses `source` (which must parse cleanly) and returns the check's diagnostics.
fn checked(source: &str) -> Vec<Diagnostic> {
    let parsed = parse_str(source).expect("test input lexes");
    assert!(
        parsed.diagnostics.is_empty(),
        "parse errors in {source:?}: {:?}",
        parsed.diagnostics
    );
    check(&parsed.template, &CheckOptions::default())
}

fn assert_ok(source: &str) {
    let diagnostics = checked(source);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics for {source:?}: {diagnostics:?}"
    );
}

/// Asserts exactly one diagnostic with `message`, and returns it.
fn assert_one(source: &str, message: &str) -> Diagnostic {
    let mut diagnostics = checked(source);
    assert_eq!(diagnostics.len(), 1, "{source:?}: {diagnostics:?}");
    let diagnostic = diagnostics.remove(0);
    assert_eq!(diagnostic.message, message, "{source:?}");
    assert!(!diagnostic.help.is_empty(), "{source:?}: no help");
    diagnostic
}

/// The byte range a diagnostic covers.
fn range(diagnostic: &Diagnostic) -> std::ops::Range<usize> {
    diagnostic.span.byte_range().start..diagnostic.end_span.byte_range().end
}

#[test]
fn checked_quoted_and_spliced_names_are_fine() {
    assert_ok(r#"p.list-pane.h2.a--b.m-2.x[on] #page-title { }"#);
    assert_ok("p.card_title.card__title--active.col-2__title.a-_b #main_nav { }");
    assert_ok(r#"p."md:flex"."Foo_bar" # "Any Id" { }"#);
    assert_ok("p.(dynamic).{ (a) \"b\" } #(id_value) { }");
    assert_ok("p.@if a { \"x\" } @else { \"y\" } { }");
}

#[test]
fn uncheckable_names_are_errors() {
    let diagnostic = assert_one("p.Foo_bar { }", "class name `Foo_bar` cannot be checked");
    assert_eq!(
        diagnostic.help,
        [
            "checked names use a-z, 0-9, `-` and `_` and start with a letter \
             (`.list-pane` -> `class::LIST_PANE`, `.card__title` -> `class::CARD··TITLE`)",
            "for a name outside that rule write `.\"Foo_bar\"` (unchecked)",
        ]
    );
    assert_eq!(range(&diagnostic), 2..9);
    let diagnostic = assert_one("p #Big { }", "id name `Big` cannot be checked");
    assert!(
        diagnostic.help[1].contains(r#"`# "Big"`"#),
        "{diagnostic:?}"
    );
}

#[test]
fn mixed_names_are_errors() {
    let diagnostic = assert_one(
        "p.md:flex { }",
        "class name `md:flex` mixes bare and quoted parts or contains `:`",
    );
    assert_eq!(
        diagnostic.help[0],
        "quote the whole name: `.\"md:flex\"` (unchecked)"
    );
    assert_one(
        r#"p.foo-"bar" { }"#,
        "class name `foo-bar` mixes bare and quoted parts or contains `:`",
    );
}

#[test]
fn checks_reach_nested_markup() {
    let source = r#"
        @if a { p.Bad { } } @else if b { p.Bad { } } @else { p.Bad { } }
        @for x in xs { p.Bad { } }
        @while c { p.Bad { } }
        @match m { 1 => p.Bad { }, _ => { p.Bad { } } }
        div { { p.Bad { } } }
    "#;
    assert_eq!(checked(source).len(), 8);
}

#[test]
fn id_reference_forms_are_fine() {
    assert_ok(r#"label for=#new-title { }"#);
    assert_ok(r#"label for=# "Free Form" { }"#);
    assert_ok("label for=(value) { }");
    assert_ok("p aria-describedby=[maybe] { }");
    for attr in [
        "for",
        "aria-labelledby",
        "aria-describedby",
        "aria-controls",
        "list",
        "form",
        "popovertarget",
    ] {
        assert_ok(&format!("p {attr}=#x {{ }}"));
    }
}

#[test]
fn id_reference_name_must_be_checkable_or_quoted() {
    let diagnostic = assert_one("label for=#Big { }", "id name `Big` cannot be checked");
    assert!(
        diagnostic.help[1].contains(r#"`for=# "Big"`"#),
        "{diagnostic:?}"
    );
}

#[test]
fn id_reference_string_literal_is_an_error() {
    let diagnostic = assert_one(
        r#"label for="new-title" { }"#,
        "`for` takes an id, not a string",
    );
    assert_eq!(
        diagnostic.help[0],
        "write `for=#new-title` (the constant `id::NEW_TITLE`, declared with `locksley::ids!`)"
    );
    assert!(diagnostic.help[1].starts_with("or pass an `Id` value: `for=(id)`"));
    assert_eq!(range(&diagnostic), 6..21);

    // A value outside the naming rule gets the general help.
    let diagnostic = assert_one(
        r#"p aria-controls="A b" { }"#,
        "`aria-controls` takes one or more ids, not a string",
    );
    assert!(diagnostic.help[0].contains("`aria-controls=#name`"));
    let diagnostic = assert_one(r#"label for="a b" { }"#, "`for` takes an id, not a string");
    assert!(diagnostic.help[0].contains("`for=#name`"));
}

#[test]
fn id_reference_string_literal_on_every_added_attribute() {
    for attr in [
        "commandfor",
        "aria-activedescendant",
        "aria-errormessage",
        "aria-details",
    ] {
        let diagnostic = assert_one(
            &format!(r#"p {attr}="menu" {{ }}"#),
            &format!("`{attr}` takes an id, not a string"),
        );
        assert_eq!(
            diagnostic.help[0],
            format!(
                "write `{attr}=#menu` (the constant `id::MENU`, declared with `locksley::ids!`)"
            )
        );
    }
    for attr in ["aria-owns", "headers", "itemref"] {
        let diagnostic = assert_one(
            &format!(r#"p {attr}="menu" {{ }}"#),
            &format!("`{attr}` takes one or more ids, not a string"),
        );
        assert_eq!(
            diagnostic.help[0],
            format!(
                "write `{attr}=#menu` (the constant `id::MENU`, declared with `locksley::ids!`)"
            )
        );
        assert!(
            diagnostic.help[1].starts_with(&format!("or pass ids: `{attr}=(ids)`")),
            "{diagnostic:?}"
        );
    }
}

#[test]
fn id_list_string_literal_suggests_the_list_form() {
    let diagnostic = assert_one(
        r#"td headers="col-title row-3" { }"#,
        "`headers` takes one or more ids, not a string",
    );
    assert_eq!(
        diagnostic.help[0],
        "write `headers=(#col-title #row-3)` (the constants `id::COL_TITLE`, `id::ROW_3`, \
         declared with `locksley::ids!`)"
    );
    // A repeated word is suggested once (`(#a #a)` would be an error itself).
    let diagnostic = assert_one(
        r#"td headers="a b a" { }"#,
        "`headers` takes one or more ids, not a string",
    );
    assert_eq!(
        diagnostic.help[0],
        "write `headers=(#a #b)` (the constants `id::A`, `id::B`, declared with \
         `locksley::ids!`)"
    );
    // One word: the single id, without parentheses.
    let diagnostic = assert_one(
        r#"p aria-labelledby="a" { }"#,
        "`aria-labelledby` takes one or more ids, not a string",
    );
    assert_eq!(
        diagnostic.help[0],
        "write `aria-labelledby=#a` (the constant `id::A`, declared with `locksley::ids!`)"
    );
    let diagnostic = assert_one("p aria-owns { }", "`aria-owns` takes one or more ids");
    assert!(
        diagnostic.help[0].contains("`aria-owns=#name`, or a list `aria-owns=(#first #second)`"),
        "{diagnostic:?}"
    );
}

#[test]
fn id_reference_without_a_value_is_an_error() {
    assert_one("label for { }", "`for` takes an id");
    assert_one("label for[on] { }", "`for` takes an id");
    assert_one(r#"label for={ "a" (b) } { }"#, "`for` takes an id");
}

const ON_OTHER_ATTRIBUTE: &str = "id references (`#name`, `(#a #b)`) are only for id-reference \
                                  attributes (one id: for, list, form, popovertarget, \
                                  commandfor, aria-activedescendant, aria-errormessage, \
                                  aria-details; one or more ids: aria-labelledby, \
                                  aria-describedby, aria-controls, aria-owns, headers, itemref)";

#[test]
fn id_reference_value_on_another_attribute_is_an_error() {
    let diagnostic = assert_one("p title=#x { }", ON_OTHER_ATTRIBUTE);
    assert_eq!(
        diagnostic.help,
        ["for `title` write a string `title=\"...\"` or a splice `title=(expr)`"]
    );
    let diagnostic = checked(r#"p "for"=#x { }"#);
    assert_eq!(diagnostic.len(), 1);
    assert_eq!(
        diagnostic[0].help,
        ["write the attribute name unquoted: `for=#name`"]
    );
    assert_eq!(checked("p id=#x { }").len(), 1);

    // A list is reported once per attribute.
    let diagnostic = assert_one("p title=(#a #b) { }", ON_OTHER_ATTRIBUTE);
    assert_eq!(range(&diagnostic), 2..15);
    let diagnostics = checked(r#"p "aria-labelledby"=(#a #b) { }"#);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].help,
        ["write the attribute name unquoted: `aria-labelledby=#name`"]
    );
    assert_one("p id=(#a #b) { }", ON_OTHER_ATTRIBUTE);
}

#[test]
fn id_lists_are_fine() {
    assert_ok(r#"p aria-labelledby=(#a #b # "c" #(x)) { }"#);
    assert_ok("p aria-labelledby=#a { }");
    assert_ok("p aria-labelledby=(#(x) #a) { }");
    assert_ok("p aria-labelledby=(list) aria-describedby=[maybe] { }");
    for attr in [
        "aria-labelledby",
        "aria-describedby",
        "aria-controls",
        "aria-owns",
        "headers",
        "itemref",
    ] {
        assert_ok(&format!("p {attr}=(#x #y) {{ }}"));
        assert_ok(&format!("p {attr}=#x {{ }}"));
    }
    for attr in [
        "for",
        "list",
        "form",
        "popovertarget",
        "commandfor",
        "aria-activedescendant",
        "aria-errormessage",
        "aria-details",
    ] {
        assert_ok(&format!("p {attr}=#x {{ }}"));
    }
}

#[test]
fn element_id_before_a_single_id_reference_is_fine() {
    // `attr=#a` is one id; the element's id comes first.
    assert_ok("p #b aria-labelledby=#a { }");
    assert_ok("label #b for=#a { }");
    assert_ok(r#"p # "b" headers=#a { }"#);
}

#[test]
fn id_list_on_a_single_id_attribute_is_an_error() {
    let diagnostic = assert_one("label for=(#a #b) { }", "`for` takes one id, not a list");
    assert_eq!(
        diagnostic.help,
        [
            "lists of ids are for aria-labelledby, aria-describedby, aria-controls, \
          aria-owns, headers, itemref"
        ]
    );
    // The whole value with its parentheses.
    assert_eq!(range(&diagnostic), 10..17);

    assert_one(
        r#"button commandfor=(#a # "b") { }"#,
        "`commandfor` takes one id, not a list",
    );
    assert_one(
        "label for=(#a #(b) #c) { }",
        "`for` takes one id, not a list",
    );
}

/// The source with the fix of its only error that has one.
fn fixed(source: &str) -> Option<String> {
    let parsed = parse_str(source).expect("test input lexes");
    let fix = check(&parsed.template, &CheckOptions::default())
        .into_iter()
        .find_map(|diagnostic| diagnostic.fix)?;
    let mut text = source.to_owned();
    text.replace_range(fix.range, &fix.replacement);
    assert_ok(&text);
    Some(text)
}

#[test]
fn misplaced_items_have_a_fix() {
    for (source, expected) in [
        (r#"p title="x" .lead {}"#, r#"p .lead title="x" {}"#),
        (r#"p title="x".lead{}"#, r#"p .lead title="x"{}"#),
        (
            r#"p.a title=(f( 1 )) .b[c] hidden #d."md:e" lang="ü" { "text" }"#,
            r#"p.a .b[c] #d ."md:e" title=(f( 1 )) hidden lang="ü" { "text" }"#,
        ),
        (r#"input type="text" .wide;"#, r#"input .wide type="text";"#),
        ("label for=#a #b {}", "label #b for=#a {}"),
        // A comment moves with the item after it, or before it at the end of its line.
        (
            "p title=\"x\" /* b */ .b /* body */ {}",
            "p /* b */ .b title=\"x\" /* body */ {}",
        ),
        (
            "p.a // a\n  title=\"x\" // x\n  // b\n  .b // b2\n  {}",
            "p.a // a\n// b\n.b // b2\ntitle=\"x\" // x\n  {}",
        ),
        (
            "p\n  // x\n  title=\"x\"\n  .b {}",
            "p .b\n// x\ntitle=\"x\" {}",
        ),
        // The line comment comes last: the body starts on a new line.
        ("p title=\"x\" // x\n  .b {}", "p .b title=\"x\" // x\n {}"),
        ("p title=\"x\" /* x */\n.b;", "p .b title=\"x\" /* x */;"),
    ] {
        assert_eq!(fixed(source).as_deref(), Some(expected), "{source:?}");
    }
    // Only where the error shows a reordered element, and not a list too.
    for source in [
        "p aria-labelledby=#a #b {}",
        "p title=\"x\" #a #b {}",
        "p #a title=\"x\" #b {}",
    ] {
        let parsed = parse_str(source).expect("test input lexes");
        let diagnostics = check(&parsed.template, &CheckOptions::default());
        assert!(!diagnostics.is_empty(), "{source}");
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| diagnostic.fix.is_none()),
            "{source}"
        );
    }
}

/// Applies the first fix until none is left; returns the source, and whether a fix was
/// unchecked.
fn repaired(source: &str, options: CheckOptions) -> (String, bool) {
    let mut text = source.to_owned();
    let mut unchecked = false;
    for _ in 0..10 {
        let parsed = parse_str(&text).unwrap_or_else(|error| panic!("{text:?}: {error}"));
        let mut diagnostics = parsed.diagnostics;
        diagnostics.extend(check(&parsed.template, &options));
        let fix = diagnostics
            .into_iter()
            .filter_map(|diagnostic| diagnostic.fix)
            .min_by_key(|fix| fix.range.start);
        let Some(fix) = fix else {
            return (text, unchecked);
        };
        unchecked |= fix.unchecked;
        text.replace_range(fix.range, &fix.replacement);
    }
    panic!("the fixes of {source:?} do not settle: {text:?}");
}

/// Asserts that the fixes turn `source` into `expected`, which has no error, and that they
/// are `unchecked`.
#[track_caller]
fn assert_repaired(source: &str, expected: &str, unchecked: bool) {
    let result = repaired(source, CheckOptions::default());
    assert_eq!(result, (expected.to_owned(), unchecked), "{source:?}");
    assert_ok(expected);
}

#[test]
fn literal_attributes_have_a_fix() {
    for (source, expected) in [
        (r#"p id="a" {}"#, "p #a {}"),
        (r#"p class="a  b" {}"#, "p .a .b {}"),
        (r#"p class="a"{}"#, "p .a{}"),
        (r#"p CLASS="a" Id="b";"#, "p .a #b;"),
        (
            r#"p title="x" class="b" #a hidden {}"#,
            r#"p .b #a title="x" hidden {}"#,
        ),
        (r#"p.c title="x" id="a" {}"#, r#"p.c #a title="x" {}"#),
        (
            r#"p title="x" /* c */ class="a" {}"#,
            r#"p /* c */ .a title="x" {}"#,
        ),
        (r#"label for="a" {}"#, "label for=#a {}"),
        (r#"p aria-labelledby="a" {}"#, "p aria-labelledby=#a {}"),
        (
            r#"p aria-labelledby=" a b " {}"#,
            "p aria-labelledby=(#a #b) {}",
        ),
        (
            r#"p { "ü" } p title="ü" id="a" {}"#,
            r#"p { "ü" } p #a title="ü" {}"#,
        ),
        (
            "p title=\"x\" // t\n  class=\"a\" // a\n  {}",
            "p .a // a\ntitle=\"x\" // t\n  {}",
        ),
        (r#"p."a"-b {}"#, "p .a-b {}"),
        (
            r#"p class="a_b card__title" id="c_d" {}"#,
            "p .a_b .card__title #c_d {}",
        ),
        // Rust does not lex `2__e`, so the constant is spliced.
        (
            r#"p class="col-2__e a" {}"#,
            "p .(class::COL_2\u{b7}\u{b7}E) .a {}",
        ),
        (r#"p class="mt- a--b" {}"#, "p .(class::MT_) .a--b {}"),
        ("p.col-2__e {}", "p .(class::COL_2\u{b7}\u{b7}E) {}"),
        (r##"label for=# "a"-b {}"##, "label for=#a-b {}"),
        // The id goes first, so it never reads as the second id of a list.
        (
            r#"p aria-labelledby="a" id="b" {}"#,
            "p #b aria-labelledby=#a {}",
        ),
        (
            r#"p aria-labelledby="a" #b {}"#,
            "p #b aria-labelledby=#a {}",
        ),
        (
            r#"p id="a" for="b" aria-owns="c d" class="e f" title=(x) {}"#,
            "p #a .e .f for=#b aria-owns=(#c #d) title=(x) {}",
        ),
    ] {
        assert_repaired(source, expected, false);
    }
}

/// The help suggests only what parses.
#[test]
fn helps_for_literal_attributes_match_the_fix() {
    for source in [r#"p id="row-" {}"#, r#"label for="row-" {}"#] {
        let help = checked(source).remove(0).help.join("\n");
        assert!(!help.contains("#row-"), "{help}");
    }
    let help = checked(r##"p aria-owns=(# "a"-b #c) {}"##).remove(0).help;
    assert_eq!(help[0], "write `#a-b`");
}

#[test]
fn names_outside_the_rule_are_quoted_by_an_unchecked_fix() {
    for (source, expected) in [
        (r#"p class="mt-4 w-1/2" {}"#, r#"p .mt-4 ."w-1/2" {}"#),
        (r#"p id="Foo" {}"#, r##"p # "Foo" {}"##),
        // An id that cannot be written bare cannot be declared either.
        (r#"p id="a-2e" {}"#, r##"p # "a-2e" {}"##),
        (r#"p id="row-" {}"#, r##"p # "row-" {}"##),
        (r#"label for="row-" {}"#, r##"label for=# "row-" {}"##),
        (r#"p class="a//b" {}"#, r#"p ."a//b" {}"#),
        (r##"p class=r#"ü/\u{e4}"# {}"##, r#"p ."ü/\\u{e4}" {}"#),
        (r#"label for="Foo" {}"#, r##"label for=# "Foo" {}"##),
        (r#"p aria-owns="a B" {}"#, r##"p aria-owns=(#a # "B") {}"##),
        ("p.Foo {}", r#"p ."Foo" {}"#),
        ("p.a.md:flex[on].b {}", r#"p.a ."md:flex"[on].b {}"#),
        ("p.mt-4.Foo{}", r#"p.mt-4 ."Foo"{}"#),
        ("p.a #Foo {}", r##"p.a # "Foo" {}"##),
        ("p #Foo.a {}", r##"p # "Foo".a {}"##),
        ("label for=#Foo {}", r##"label for=# "Foo" {}"##),
        (
            "p aria-owns=(#a #Foo) {}",
            r##"p aria-owns=(#a # "Foo") {}"##,
        ),
        (r#"p title="x" .Foo {}"#, r#"p ."Foo" title="x" {}"#),
    ] {
        assert_repaired(source, expected, true);
    }
}

/// The block is kept as it is: only its author knows where one name in it ends.
#[test]
fn blocks_of_names_are_kept_by_an_unchecked_fix() {
    for (source, expected) in [
        (r#"p class={ "a " (b) } {}"#, r#"p .{ "a " (b) } {}"#),
        (r#"p CLASS={"a-"(b)"c"}{}"#, r#"p .{"a-"(b)"c"}{}"#),
        (r#"p id={ (b) "-a" };"#, r##"p #{ (b) "-a" };"##),
        ("p class={} {}", "p .{} {}"),
        (
            r#"p title="ü" id={ "x" (y) } class={ @if a { "b" } @else { (c) } } hidden {}"#,
            r##"p #{ "x" (y) } .{ @if a { "b" } @else { (c) } } title="ü" hidden {}"##,
        ),
        (
            "p title=\"x\" class={ // Note.\n  \"a \" /* b */ (b)\n} {}",
            "p .{ // Note.\n  \"a \" /* b */ (b)\n} title=\"x\" {}",
        ),
        (
            r#"p #a class={ "b" (c) } for="d" {}"#,
            r#"p #a .{ "b" (c) } for=#d {}"#,
        ),
    ] {
        assert_repaired(source, expected, true);
    }
    let help = checked(r#"p class={ "a " (b) } {}"#).remove(0).help;
    assert_eq!(help[1], "or keep the block: `.{ .. }` (unchecked)");
    // An id is better written `#(expr)`, and `strict-values` rejects the block.
    let help = checked(r#"p id={ "a-" (b) } {}"#).remove(0).help;
    assert!(!help.concat().contains("block"), "{help:?}");
}

#[test]
fn literal_attributes_without_a_fix() {
    for source in [
        r#"p id="" {}"#,
        r#"p id="a b" {}"#,
        r#"p id=" a" {}"#,
        r#"p class="" {}"#,
        r#"p class="a"hidden {}"#,
        r#"p id="a"hidden {}"#,
        r#"p class=/* c */"a" {}"#,
        // The browser takes the first of two attributes.
        r#"p.b class="a" {}"#,
        r#"p.(b) class="a" {}"#,
        r#"p class="a" class="b" {}"#,
        r#"p class=[b] Class="a" {}"#,
        r#"p "class"="b" class="a" {}"#,
        r#"p #b id="a" {}"#,
        r#"p id=(b) id="a" {}"#,
        // It is unclear whose id `#b` is.
        r#"p aria-labelledby=#a #b class="c" {}"#,
        r#"p.b class={ "a" (c) } {}"#,
        r#"p class={ "a" } class="b" {}"#,
        r#"p #b id={ "a" (c) } {}"#,
        r#"p class=/* c */{ "a" } {}"#,
        r#"p aria-labelledby=#a #b class={ "c" } {}"#,
        r#"label for="" {}"#,
        r#"label for="a b" {}"#,
        r#"label for=" a" {}"#,
        r#"label for="a"hidden {}"#,
        r#"p aria-labelledby="a a" {}"#,
        r#"p aria-labelledby={ "a" } {}"#,
        r#"p."a"-b"c"x {}"#,
        "p ./* c */Foo {}",
        // A comment can end with the sigil.
        "p . // Note.\n  Foo {}",
        "p # // Note #\n  Foo {}",
        "p # /* c */ Foo {}",
        r#"p title="x" #a #b class="c" {}"#,
        // It would read as the list `(#a #b #c)`.
        r#"p aria-labelledby="a" #b #c {}"#,
    ] {
        assert_eq!(
            repaired(source, CheckOptions::default()),
            (source.to_owned(), false)
        );
    }
}

#[test]
fn unknown_data_names_are_quoted_by_an_unchecked_fix() {
    let datastar = CheckOptions { datastar: true };
    for (source, expected) in [
        (r#"p data-theme="dark" {}"#, r#"p "data-theme"="dark" {}"#),
        ("p data-theme:x-y {}", r#"p "data-theme:x-y" {}"#),
        (
            "p.a data-theme=(x) hidden;",
            r#"p.a "data-theme"=(x) hidden;"#,
        ),
    ] {
        assert_eq!(repaired(source, datastar), (expected.to_owned(), true));
    }
    // A comment would be lost.
    let source = "p data-theme/* c */-b {}";
    assert_eq!(repaired(source, datastar), (source.to_owned(), false));
    for source in [
        // It can be a typo.
        "p data-on-click=(x) {}",
        "p data-shw=(x) {}",
        "p data-theme=$x {}",
        "p data-theme=js!{ $x } {}",
        "p data-theme=#a {}",
        // `.card` was meant as a class.
        "p data-theme:x .card {}",
        "p data-a__b .\"card\" {}",
    ] {
        assert_eq!(repaired(source, datastar), (source.to_owned(), false));
    }
}

/// The macros parse tokens, which know no text.
#[test]
fn tokens_have_no_fix() {
    let tokens = r#"p.Foo id="a" for="b" { p title="x" .c {} }"#
        .parse()
        .expect("lexes");
    let parsed = locksley_syntax::parse_tokens(tokens);
    let diagnostics = check(&parsed.template, &CheckOptions::default());
    assert_eq!(diagnostics.len(), 4);
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.fix.is_none())
    );
}

#[test]
fn spellings_with_a_literal_form_are_lints() {
    // `locksley_syntax::lint`: they render the same.
    for source in [
        "div.(class::LIST_PANE)[on] { }",
        "input #(id::NEW_TITLE);",
        "input id=(id::NEW_TITLE);",
        "label for=(id::NEW_TITLE) { }",
        "label for=#(x) { }",
        "label for=(#a) { }",
        "p aria-labelledby=(#(x)) { }",
        "p aria-labelledby=(#a #(id::B)) { }",
        "div #(id::task__(7)) { }",
        "div #(id!{task-(7)}) { }",
    ] {
        assert_ok(source);
    }
}

#[test]
fn repeated_id_in_a_list_is_an_error() {
    let diagnostic = assert_one(
        "p aria-labelledby=(#a #b #a) { }",
        "`#a` appears twice in `aria-labelledby`",
    );
    assert_eq!(range(&diagnostic), 25..27);
    assert_one(
        r#"p headers=(# "x" #y # "x") { }"#,
        r#"`# "x"` appears twice in `headers`"#,
    );
    // Spliced items are only known at runtime.
    assert_ok("p headers=(#(a) #(a)) { }");
}

#[test]
fn list_item_names_follow_the_naming_rule() {
    let diagnostic = assert_one(
        "p aria-labelledby=(#a #Big) { }",
        "id name `Big` cannot be checked",
    );
    assert!(
        diagnostic.help[1].contains(r#"`# "Big"`"#),
        "{diagnostic:?}"
    );
    let diagnostic = assert_one(
        "p aria-labelledby=(#Big #a) { }",
        "id name `Big` cannot be checked",
    );
    assert!(
        diagnostic.help[1].contains(r#"`# "Big"`"#),
        "{diagnostic:?}"
    );
    let diagnostic = assert_one(
        "p aria-labelledby=#Big { }",
        "id name `Big` cannot be checked",
    );
    assert!(
        diagnostic.help[1].contains(r#"`aria-labelledby=# "Big"`"#),
        "{diagnostic:?}"
    );
    assert_one(
        "p aria-labelledby=(#a #md:x) { }",
        "id name `md:x` mixes bare and quoted parts or contains `:`",
    );
}

/// The ordering error's message for the misplaced items `items` (as in the message) after
/// the attribute `attr`.
fn order_message(items: &str, attr: &str) -> String {
    let verb = if items.contains(" and ") {
        "come"
    } else {
        "comes"
    };
    format!(
        "{items} {verb} after the attribute `{attr}`: an element's `#id` and `.class`es come \
         before its named attributes"
    )
}

/// Asserts exactly one diagnostic, the ordering error for `items` after `attr` with the
/// single help `write `{reordered}``, covering `covered`; with and without the Datastar
/// option.
fn assert_order(source: &str, items: &str, attr: &str, reordered: &str, covered: &str) {
    for options in [CheckOptions::default(), CheckOptions { datastar: true }] {
        let parsed = parse_str(source).expect("test input lexes");
        assert!(
            parsed.diagnostics.is_empty(),
            "parse errors in {source:?}: {:?}",
            parsed.diagnostics
        );
        let diagnostics = check(&parsed.template, &options);
        let [diagnostic] = diagnostics.as_slice() else {
            panic!("{source:?} ({options:?}): expected one diagnostic: {diagnostics:?}");
        };
        assert_eq!(diagnostic.message, order_message(items, attr), "{source:?}");
        assert_eq!(
            diagnostic.help,
            [format!("write `{reordered}`")],
            "{source:?}"
        );
        assert_eq!(&source[range(diagnostic)], covered, "{source:?}");
    }
}

#[test]
fn ids_and_classes_before_attributes_are_fine() {
    for options in [CheckOptions::default(), CheckOptions { datastar: true }] {
        for source in [
            r#"p #intro .lead title="x" { }"#,
            r#"p.a.b #c title="x" lang="en" { }"#,
            "p.a #b { }",
            ".a #b { }",
            r#"p title="x" lang="en" { }"#,
            "p #b aria-labelledby=(#a #c) { }",
        ] {
            let parsed = parse_str(source).expect("test input lexes");
            let diagnostics = check(&parsed.template, &options);
            assert!(diagnostics.is_empty(), "{source:?}: {diagnostics:?}");
        }
    }
    assert_ok(r#"p.a.b #c title="x" data-x="y" { }"#);
}

#[test]
fn a_class_or_id_after_an_attribute_is_an_error() {
    assert_order(
        r#"p title="x" .lead { }"#,
        "`.lead`",
        "title",
        r#"p .lead title="x" {}"#,
        ".lead",
    );
    // Toggled, spliced and quoted classes.
    assert_order(
        r#"p title="x" .open[is_open] { }"#,
        "`.open[is_open]`",
        "title",
        r#"p .open[is_open] title="x" {}"#,
        ".open[is_open]",
    );
    assert_order(
        r#"p title="x" .(name) { }"#,
        "`.(name)`",
        "title",
        r#"p .(name) title="x" {}"#,
        ".(name)",
    );
    assert_order(
        r#"p title="x" ."md:flex" { }"#,
        r#"`."md:flex"`"#,
        "title",
        r#"p ."md:flex" title="x" {}"#,
        r#"."md:flex""#,
    );
    // Ids: literal, quoted, spliced.
    assert_order(
        r#"p title="x" #main { }"#,
        "`#main`",
        "title",
        r#"p #main title="x" {}"#,
        "#main",
    );
    assert_order(
        r#"p title="x" # "Main" { }"#,
        r#"`# "Main"`"#,
        "title",
        r#"p # "Main" title="x" {}"#,
        r#"# "Main""#,
    );
    assert_order(
        r#"p title="x" #(id) { }"#,
        "`#(id)`",
        "title",
        r#"p #(id) title="x" {}"#,
        "#(id)",
    );
}

#[test]
fn several_misplaced_items_are_listed_in_one_error() {
    assert_order(
        r#"input type="text" .wide name=(name) #title;"#,
        "`.wide` and `#title`",
        "type",
        r#"input .wide #title type="text" name=(name);"#,
        ".wide",
    );
    assert_order(
        r#"p.x title="x" .a .b lang="en" #c { "text" }"#,
        "`.a`, `.b` and `#c`",
        "title",
        r#"p .x .a .b #c title="x" lang="en" { .. }"#,
        ".a",
    );
}

#[test]
fn the_reordered_element_keeps_its_shape() {
    // An unnamed element.
    assert_order(
        r#".a title="x" .b { "text" }"#,
        "`.b`",
        "title",
        r#".a .b title="x" { .. }"#,
        ".b",
    );
    // A void element, the `/` form (a parse error, so checked on its own).
    assert_order(
        r#"br title="x" .a;"#,
        "`.a`",
        "title",
        r#"br .a title="x";"#,
        ".a",
    );
    let (parse_messages, diagnostics) = parse_and_check(r#"br title="x" .a /"#);
    assert_eq!(parse_messages.len(), 1, "{parse_messages:?}");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].help, [r#"write `br .a title="x";`"#]);
    // A quoted attribute name, a valueless attribute, the legacy `?`.
    assert_order(
        r#"p "data-theme"="x" .a { }"#,
        "`.a`",
        r#""data-theme""#,
        r#"p .a "data-theme"="x" {}"#,
        ".a",
    );
    assert_order(
        "input disabled .a;",
        "`.a`",
        "disabled",
        "input .a disabled;",
        ".a",
    );
    assert_order(
        "input checked?[on] .a;",
        "`.a`",
        "checked",
        "input .a checked?[on];",
        ".a",
    );
    // Other values as written: options, blocks, id references, lists.
    assert_order(
        r#"label for=#a hidden=[maybe] title={ "a" (b) } .x { }"#,
        "`.x`",
        "for",
        r#"label .x for=#a hidden=[maybe] title={ .. } {}"#,
        ".x",
    );
    assert_order(
        "p aria-labelledby=(#a #b) .x { }",
        "`.x`",
        "aria-labelledby",
        "p .x aria-labelledby=(#a #b) {}",
        ".x",
    );
}

#[test]
fn long_values_are_elided_in_the_reordered_element() {
    assert_order(
        "p title=(some_long_function_name(argument)) .a { }",
        "`.a`",
        "title",
        "p .a title=(..) {}",
        ".a",
    );
    assert_order(
        "p title=(a + b) .a { }",
        "`.a`",
        "title",
        "p .a title=(..) {}",
        ".a",
    );
    assert_order(
        r#"p title="a title that is rather long" .a { }"#,
        "`.a`",
        "title",
        r#"p .a title=".." {}"#,
        ".a",
    );
    assert_order(
        "p title=(x) .a[very_long_condition_name.is_on] { }",
        "`.a[..]`",
        "title",
        "p .a[..] title=(x) {}",
        ".a[very_long_condition_name.is_on]",
    );
}

/// Parses `source` and returns the parser's and the check's messages.
fn parse_and_check(source: &str) -> (Vec<String>, Vec<Diagnostic>) {
    let parsed = parse_str(source).expect("test input lexes");
    let parse_messages = parsed
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.clone())
        .collect();
    (
        parse_messages,
        check(&parsed.template, &CheckOptions::default()),
    )
}

#[test]
fn an_id_after_a_single_id_list_value_suggests_the_list() {
    let source = r#"p aria-labelledby=#a #b { "x" }"#;
    let (parse_messages, diagnostics) = parse_and_check(source);
    assert!(parse_messages.is_empty(), "{parse_messages:?}");
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one diagnostic: {diagnostics:?}");
    };
    assert_eq!(diagnostic.message, order_message("`#b`", "aria-labelledby"));
    assert_eq!(
        diagnostic.help,
        [
            "a list of ids is written in parentheses: `aria-labelledby=(#first #second)`",
            "if `#b` is the element's id, write it first: `p #b aria-labelledby=#a { .. }`",
        ]
    );
    // From the value to the end of the run.
    assert_eq!(&source[range(diagnostic)], "#a #b");

    // A longer run (the parser adds its duplicate-id error), quoted and spliced ids: only
    // the list help (an element has one id, so no reordered element).
    let source = r#"p aria-labelledby=#a #b # "c" #(d) { }"#;
    let (parse_messages, diagnostics) = parse_and_check(source);
    assert_eq!(parse_messages.len(), 2, "{parse_messages:?}");
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one diagnostic: {diagnostics:?}");
    };
    assert_eq!(
        diagnostic.message,
        order_message(r#"`#b`, `# "c"` and `#(d)`"#, "aria-labelledby")
    );
    assert_eq!(
        diagnostic.help,
        [r#"a list of ids is written in parentheses: `aria-labelledby=(#first #second)`"#]
    );
    assert_eq!(&source[range(diagnostic)], r#"#a #b # "c" #(d)"#);

    // An element with an id already: the parser's duplicate-id error, and only the list.
    let source = "p #main aria-labelledby=#a #b { }";
    let (parse_messages, diagnostics) = parse_and_check(source);
    assert_eq!(parse_messages, ["duplicate id (`#`) attribute specified"]);
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one diagnostic: {diagnostics:?}");
    };
    assert_eq!(
        diagnostic.help,
        ["a list of ids is written in parentheses: `aria-labelledby=(#first #second)`"]
    );
    assert_eq!(&source[range(diagnostic)], "#a #b");

    // A long spliced id is elided in the message and the reordered element.
    let source = "p aria-labelledby=#a #(row.label_id_for_this_row) { }";
    let diagnostics = checked(source);
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one diagnostic: {diagnostics:?}");
    };
    assert_eq!(
        diagnostic.message,
        order_message("`#(..)`", "aria-labelledby")
    );
    assert_eq!(
        diagnostic.help,
        [
            "a list of ids is written in parentheses: `aria-labelledby=(#first #second)`",
            "if `#(..)` is the element's id, write it first: `p #(..) aria-labelledby=#a {}`",
        ]
    );

    let diagnostics = checked("p aria-labelledby=#a #a { }");
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one diagnostic: {diagnostics:?}");
    };
    assert_eq!(diagnostic.message, order_message("`#a`", "aria-labelledby"));
    assert_eq!(
        diagnostic.help,
        [
            "a list of ids is written in parentheses: `aria-labelledby=(#first #second)`",
            "if `#a` is the element's id, write it first: `p #a aria-labelledby=#a {}`",
        ]
    );

    // The attribute name compares case-insensitively.
    let diagnostics = checked("p ARIA-LABELLEDBY=#a #b { }");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].help[0],
        "a list of ids is written in parentheses: `ARIA-LABELLEDBY=(#first #second)`"
    );

    // The run ends at anything else; the message still lists every misplaced item.
    let source = "p #x aria-labelledby=#a #b.c #d { }";
    let (_, diagnostics) = parse_and_check(source);
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one diagnostic: {diagnostics:?}");
    };
    assert_eq!(
        diagnostic.message,
        order_message("`#b`, `.c` and `#d`", "aria-labelledby")
    );
    assert_eq!(
        diagnostic.help,
        ["a list of ids is written in parentheses: `aria-labelledby=(#first #second)`"]
    );
    assert_eq!(&source[range(diagnostic)], "#a #b");
    let (_, diagnostics) = parse_and_check("p aria-labelledby=#a #b #c.d #e { }");
    assert_eq!(
        diagnostics[0].help,
        ["a list of ids is written in parentheses: `aria-labelledby=(#first #second)`"]
    );
}

#[test]
fn an_element_with_two_ids_gets_no_reordered_element() {
    // The reordered element would keep both ids; the parser reports the duplicate.
    let source = r#"p #main title="x" #other { }"#;
    let (parse_messages, diagnostics) = parse_and_check(source);
    assert_eq!(parse_messages, ["duplicate id (`#`) attribute specified"]);
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one diagnostic: {diagnostics:?}");
    };
    assert_eq!(diagnostic.message, order_message("`#other`", "title"));
    assert!(diagnostic.help.is_empty(), "{diagnostic:?}");
    assert_eq!(&source[range(diagnostic)], "#other");
}

#[test]
fn an_id_after_other_attributes_gets_only_the_reordered_element() {
    // A single-id attribute: a list is wrong there.
    assert_order(
        "label for=#a #b { }",
        "`#b`",
        "for",
        "label #b for=#a {}",
        "#b",
    );
    // Not directly after the value, or the value is a list already.
    assert_order(
        "p aria-labelledby=#a .c #b { }",
        "`.c` and `#b`",
        "aria-labelledby",
        "p .c #b aria-labelledby=#a {}",
        ".c",
    );
    assert_order(
        "p aria-labelledby=(#a #b) #y { }",
        "`#y`",
        "aria-labelledby",
        "p #y aria-labelledby=(#a #b) {}",
        "#y",
    );
    // The message names the first attribute; the list help still applies.
    let diagnostics = checked(r#"p title="x" aria-labelledby=#a #b { }"#);
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one diagnostic: {diagnostics:?}");
    };
    assert_eq!(diagnostic.message, order_message("`#b`", "title"));
    assert_eq!(
        diagnostic.help,
        [
            "a list of ids is written in parentheses: `aria-labelledby=(#first #second)`",
            r#"if `#b` is the element's id, write it first: `p #b title="x" aria-labelledby=#a {}`"#,
        ]
    );
    // A single spliced id value is printed in its preferred form `attr=(x)` in
    // the reordered element.
    let diagnostics = checked("p aria-describedby=#(x) #(y) { }");
    let order = diagnostics
        .iter()
        .find(|d| d.message == order_message("`#(y)`", "aria-describedby"))
        .unwrap_or_else(|| panic!("no ordering error: {diagnostics:?}"));
    assert_eq!(
        order.help,
        [
            "a list of ids is written in parentheses: `aria-describedby=(#first #second)`",
            "if `#(y)` is the element's id, write it first: `p #(y) aria-describedby=(x) {}`",
        ]
    );
    let diagnostics = checked("label for=#(x) #b { }");
    let order = diagnostics
        .iter()
        .find(|d| d.message == order_message("`#b`", "for"))
        .unwrap_or_else(|| panic!("no ordering error: {diagnostics:?}"));
    assert_eq!(order.help, ["write `label #b for=(x) {}`"]);
    // A quoted name is not an id-reference attribute (reported on its own).
    let source = r#"p "aria-labelledby"=#a #b { }"#;
    let diagnostics = checked(source);
    assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    assert_eq!(
        diagnostics[1].message,
        order_message("`#b`", r#""aria-labelledby""#)
    );
    assert_eq!(
        diagnostics[1].help,
        [r#"write `p #b "aria-labelledby"=#a {}`"#]
    );
}

/// The formatter corpus's examples (`fmt/tests/corpus/examples/`) parse and write every
/// element's id and classes before its named attributes.
#[test]
fn corpus_examples_need_no_reordering() {
    let order = "an element's `#id` and `.class`es come before its named attributes";
    let views = corpus_views();
    for options in [CheckOptions::default(), CheckOptions { datastar: true }] {
        for (name, body) in &views {
            let parsed = parse_str(body).unwrap_or_else(|error| panic!("{name}: {error}"));
            for diagnostic in check(&parsed.template, &options) {
                assert!(
                    !diagnostic.message.contains(order),
                    "{name}: {}",
                    diagnostic.message
                );
            }
        }
    }
}

#[test]
fn id_and_class_string_literals_are_errors() {
    let diagnostic = assert_one(
        r#"p id="page-title" { }"#,
        "write ids with `#name`, not `id=\"...\"`",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write `#page-title` (checked against `id::PAGE_TITLE`)",
            "or `# \"page-title\"` (unchecked)",
            "for a computed value write `id=(expr)` or `id=[option]`; a quoted attribute \
             name `\"id\"=\"...\"` is not checked",
        ]
    );
    let diagnostic = assert_one(
        r#"p class="list-pane active" { }"#,
        "write classes with `.name`, not `class=\"...\"`",
    );
    assert_eq!(
        diagnostic.help[0],
        "write `.list-pane.active` (checked against `class::LIST_PANE`, `class::ACTIVE`)"
    );
    assert_eq!(
        diagnostic.help[1],
        "or `.\"list-pane\".\"active\"` (unchecked)"
    );
    let diagnostic = assert_one(
        r#"p class="md:flex" { }"#,
        "write classes with `.name`, not `class=\"...\"`",
    );
    assert_eq!(diagnostic.help[0], "or `.\"md:flex\"` (unchecked)");
}

#[test]
fn dynamic_id_and_class_attributes_are_fine() {
    assert_ok("p id=(value) class=(value) { }");
    assert_ok("p id=[maybe] class=[maybe] { }");
}

#[test]
fn id_and_class_attribute_names_ignore_case() {
    assert_one(
        r#"p ID="x" { }"#,
        "write ids with `#name`, not `ID=\"...\"`",
    );
    assert_one(
        r#"p CLASS="a" { }"#,
        "write classes with `.name`, not `CLASS=\"...\"`",
    );
    assert_one(r#"label For="x" { }"#, "`For` takes an id, not a string");
    assert_one(
        r#"p ARIA-CONTROLS="x" { }"#,
        "`ARIA-CONTROLS` takes one or more ids, not a string",
    );
    assert_ok("label For=#x FOR=(value) { }");
}

#[test]
fn id_and_class_take_only_splices_and_options() {
    for source in [
        r#"p id={ "x" } { }"#,
        r#"p id=@if c { "x" } @else { "y" } { }"#,
        "p id { }",
        "p id[on] { }",
    ] {
        let diagnostic = assert_one(
            source,
            "write ids with `#name`; `id` takes only `(expr)` or `[option]`",
        );
        assert_eq!(
            diagnostic.help[0],
            "write `#name` (checked against `id::NAME`)"
        );
    }
    for source in [
        r#"p class={ "a " "b" } { }"#,
        "p class={ \"a \" (b) } { }",
        "p class=@match x { 1 => \"one\", _ => \"many\" } { }",
    ] {
        assert_one(
            source,
            "write classes with `.name`; `class` takes only `(expr)` or `[option]`",
        );
    }
}

#[test]
fn no_quoted_form_for_an_impossible_id() {
    for source in [r#"p id="" { }"#, r#"p id="a b" { }"#] {
        let diagnostic = assert_one(source, "write ids with `#name`, not `id=\"...\"`");
        assert!(
            diagnostic
                .help
                .iter()
                .all(|help| !help.contains("unchecked")),
            "{source}: {diagnostic:?}"
        );
    }
}

#[test]
fn quoted_attribute_names_are_unchecked() {
    assert_ok(r#"p "id"="x" "class"="x y" "for"="x" { }"#);
}

#[test]
fn other_attributes_are_not_checked() {
    assert_ok(r#"a href="x" title="y" data-a:b="c" { }"#);
}

#[test]
fn indirect_splices_are_not_reported() {
    assert_ok("div.(if c { class::A } else { class::B }) { }");
    assert_ok("div.(styles::LIST_PANE) { }");
    assert_ok("div.(class::List_Pane) { }");
    assert_ok("div.(id::X) #(class::X) { }");
    assert_ok("label for=(class::X) { }");
}

#[test]
fn families_are_fine_in_every_place() {
    assert_ok("div #task-(task) .trow { }");
    assert_ok("div #user-(user.id)-access { }");
    assert_ok("div #row-(level.key())-(task) { }");
    assert_ok("div #a-(1)-(2)-(3)-(4) { }");
    assert_ok("label for=#row-link-(task) { }");
    assert_ok("p aria-describedby=(#hint #theme-desc-(key)) { }");
    assert_ok("p aria-controls=(#task-(a) #task-(b)) { }");
    assert_ok("p aria-labelledby=#task-(a) { }");
    // Digits after the first part, and a keyword as a part.
    assert_ok("div #type-(1)-2x { }");
    // The other forms of an element id are untouched.
    assert_ok("div #(id_value) { }");
    assert_ok("div #{ \"a\" (b) } { }");
}

#[test]
fn a_hole_holds_a_value() {
    let diagnostic = assert_one(
        "div #task-() { }",
        "a hole holds a value: write an expression in the parentheses",
    );
    assert_eq!(diagnostic.help, ["write `#task-(id)`"]);
    assert_eq!(range(&diagnostic), 10..12);
    let diagnostic = assert_one(
        "label for=#user-()-access { }",
        "a hole holds a value: write an expression in the parentheses",
    );
    assert_eq!(diagnostic.help, ["write `for=#user-(id)-access`"]);
}

#[test]
fn a_quoted_family_is_an_error() {
    let diagnostic = assert_one(
        r#"div # "task"-(1) { }"#,
        "a quoted id is unchecked and has no holes",
    );
    assert_eq!(diagnostic.help.len(), 2);
    assert!(diagnostic.help[0].contains("`#task-(1)`"), "{diagnostic:?}");
    assert_one(
        r#"p aria-labelledby=(#a # "x"-(1)) { }"#,
        "a quoted id is unchecked and has no holes",
    );
}

#[test]
fn names_that_do_not_lex_are_quoted() {
    let diagnostic = assert_one(
        "p.col-2__element { }",
        "class name `col-2__element` does not compile unquoted: Rust reads its part that starts \
         with a digit as a malformed number",
    );
    assert_eq!(
        diagnostic.help,
        [r#"write `.(class::COL_2··ELEMENT)`, or `."col-2__element"` (unchecked)"#]
    );
    let diagnostic = assert_one(
        "p #m-2e { }",
        "id name `m-2e` does not compile unquoted: Rust reads its part that starts with a digit \
         as a malformed number",
    );
    assert_eq!(diagnostic.help, [r##"write `# "m-2e"` (unchecked)"##]);
    let diagnostic = assert_one(
        r#"p class="card__title col-2__element" { }"#,
        r#"write classes with `.name`, not `class="..."`"#,
    );
    assert_eq!(
        diagnostic.help[0],
        "write `.card__title.(class::COL_2··ELEMENT)` (checked against `class::CARD··TITLE`, \
         `class::COL_2··ELEMENT`)"
    );
    let diagnostic = assert_one(
        r#"p class="m-2 col-2__element" { }"#,
        r#"write classes with `.name`, not `class="..."`"#,
    );
    assert!(
        diagnostic.help[0].starts_with("write `.m-2 .(class::COL_2··ELEMENT)` "),
        "{diagnostic:?}"
    );
    assert_ok("p.m-2 .(class::COL_2··ELEMENT) { }");
    let diagnostic = assert_one(
        r#"p id="col-2__element" { }"#,
        r#"write ids with `#name`, not `id="..."`"#,
    );
    assert_eq!(
        diagnostic.help[0],
        r##"or `# "col-2__element"` (unchecked)"##
    );
    let diagnostic = assert_one(
        r#"p class="card-" { }"#,
        r#"write classes with `.name`, not `class="..."`"#,
    );
    assert_eq!(
        diagnostic.help[0],
        "write `.(class::CARD_)` (checked against `class::CARD_`)"
    );
    let diagnostic = assert_one(
        r#"label for="col-2__element" { }"#,
        "`for` takes an id, not a string",
    );
    assert!(diagnostic.help[0].contains("`for=#name`"), "{diagnostic:?}");
    let diagnostic = assert_one(
        r#"p class="card__title" { }"#,
        r#"write classes with `.name`, not `class="..."`"#,
    );
    assert_eq!(
        diagnostic.help[0],
        "write `.card__title` (checked against `class::CARD··TITLE`)"
    );
}

#[test]
fn a_family_name_follows_the_naming_rule() {
    let diagnostic = assert_one(
        "div #Task-(1) { }",
        "id family name `Task-(1)` cannot be checked",
    );
    assert_eq!(diagnostic.help.len(), 2);
    let diagnostic = assert_one(
        "div #task_a-(1) { }",
        "id family name `task_a-(1)` cannot be checked",
    );
    assert_eq!(
        diagnostic.help[0],
        "id families use a-z, 0-9 and `-` and start with a letter (`#book-(id)`)"
    );
    assert_one("div #a:(1) { }", "id family name `a:(1)` cannot be checked");
    assert_one(
        "div #a--(1) { }",
        "id family name `a--(1)` has an empty part next to `-`",
    );
    let diagnostic = assert_one(
        "div #a-(1)-(2)-(3)-(4)-(5) { }",
        "an id family has at most 4 holes, `a-(1)-(2)-(3)-(4)-(5)` has 5",
    );
    assert!(diagnostic.help[0].contains("Id::new"), "{diagnostic:?}");
}

#[test]
fn a_family_in_a_list_follows_the_rules_too() {
    assert_one(
        "p aria-labelledby=(#a #b-()) { }",
        "a hole holds a value: write an expression in the parentheses",
    );
}

#[test]
fn a_hole_keeps_its_source_text_in_messages() {
    // In tools mode a hole keeps its source text when short.
    assert_one(
        "div #a--(level.key()) { }",
        "id family name `a--(level.key())` has an empty part next to `-`",
    );
}

#[test]
fn a_repeated_family_in_a_list_is_an_error() {
    assert_one(
        "p aria-labelledby=(#task-(1) #b #task-(1)) { }",
        "`#task-(1)` appears twice in `aria-labelledby`",
    );
    assert_ok("p aria-labelledby=(#task-(1) #task-(2)) { }");
}

#[test]
fn a_family_after_an_attribute_is_misplaced() {
    let diagnostic = assert_one(
        "p title=\"x\" #task-(1) { }",
        "`#task-(1)` comes after the attribute `title`: an element's `#id` and `.class`es \
         come before its named attributes",
    );
    assert_eq!(diagnostic.help, ["write `p #task-(1) title=\"x\" {}`"]);
}

#[test]
fn an_id_after_a_single_family_reference_suggests_the_list() {
    let diagnostic = assert_one(
        "p aria-labelledby=#task-(1) #b { }",
        "`#b` comes after the attribute `aria-labelledby`: an element's `#id` and `.class`es \
         come before its named attributes",
    );
    assert_eq!(
        diagnostic.help[0],
        "a list of ids is written in parentheses: `aria-labelledby=(#first #second)`"
    );
}

#[test]
fn quoted_attribute_names_must_be_names() {
    assert_ok(r#"p "data-theme"="dark" "x:y"=(a) "@click"="b" { }"#);
    assert_one(
        r#"p "x onclick"="y" { }"#,
        "`\"x onclick\"` is not an attribute name: it contains the whitespace character U+0020",
    );
    assert_one(
        r#"p ""="y" { }"#,
        "`\"\"` is not an attribute name: it is empty",
    );
    assert_one(
        r#"p "a=b"=(x) { }"#,
        "`\"a=b\"` is not an attribute name: it contains `=`",
    );
}

#[test]
fn event_handlers_take_a_literal_or_nothing() {
    assert_ok(r#"button onclick="history.back()" { }"#);
    assert_ok("button onclick { }");
    assert_ok("button onclick[on] { }");
    assert_ok(r#"button "onclick"=(x) only=(x) onboarding-step=[y] { }"#);
    let diagnostic = assert_one(
        "button OnClick=(x) { }",
        "event handler attributes take only a literal: `OnClick=(..)` would run text as script",
    );
    assert_eq!(diagnostic.help.len(), 2);
    assert_one(
        "button onclick=[x] { }",
        "event handler attributes take only a literal: `onclick=[..]` would run text as script",
    );
    assert_one(
        r#"button onclick={ "go(" (x) ")" } { }"#,
        "event handler attributes take only a literal: `onclick={ .. }` would run text as script",
    );
}

#[test]
fn animated_urls_take_only_literals() {
    for source in [
        // Another attribute, or none, is animated.
        r#"animate attributeName="opacity" values=(x) from=[y] to={ (z) } by=(w) { }"#,
        r#"animate attributeName=" opacity " values=(x) { }"#,
        r#"animateTransform attributeName="transform" values=(x) by=(y) { }"#,
        "animate values=(x) { }",
        "animate attributeName values=(x) { }",
        // Literals are the author's.
        r#"animate attributeName="href" values="/a;/b" from="/a" to={ "/" "b" } { }"#,
        r#"animate attributeName="href" by="/a" { }"#,
        r#"animate attributeName=" href" values="/a;/b" { }"#,
        r#"animateTransform attributeName="href" to="/a" { }"#,
        r#"set attributeName=(x) to="/b" { }"#,
        // Quoted names are unchecked.
        r#"animate attributeName="href" "values"=(x) { }"#,
        r#"animate attributeName=(x) "to"=(y) { }"#,
        r#"animateTransform attributeName="href" "by"=(x) { }"#,
        // Attributes and elements outside the rule.
        r#"animate attributeName="href" dur=(x) { }"#,
        r#"animateMotion attributeName="href" to=(x) by=(y) { }"#,
        r#"p attributeName="href" to=(x) { }"#,
    ] {
        assert_ok(source);
    }

    let diagnostic = assert_one(
        r#"svg { a { animate attributeName="href" values=(url) { } } }"#,
        "`values=(..)` would animate `href` to an unchecked URL: with `attributeName=\"href\"`, \
         `values` takes only a literal",
    );
    assert_eq!(diagnostic.help.len(), 2);
    let diagnostic = assert_one(
        "set attributeName=(name) to=(url) { }",
        "`to=(..)` could animate a URL attribute to an unchecked URL: `attributeName` is not a \
         literal",
    );
    assert_eq!(diagnostic.help.len(), 2);
    for name in [" href", "href ", "\\t\\n\\r\\u{c}href"] {
        assert_one(
            &format!(r#"animate attributeName="{name}" values=(x) {{ }}"#),
            "`values=(..)` would animate `href` to an unchecked URL: with \
             `attributeName=\"href\"`, `values` takes only a literal",
        );
    }

    for source in [
        r#"animate attributeName="xlink:href" values=(x) { }"#,
        r#"animate attributeName={ " hr" "ef " } values=(x) { }"#,
        r#"animate attributeName="href" by=(x) { }"#,
        r#"set attributeName=(x) by=[y] { }"#,
        r#"animateTransform attributeName="href" values=(x) { }"#,
        r#"animateTransform attributeName=" xlink:href " by={ "/a" (x) } { }"#,
        r#"animateTransform attributeName=(x) to=(y) { }"#,
        r#"animate attributeName={ "hr" "ef" } values=(x) { }"#,
        r#"animate "attributeName"="href" values=(x) { }"#,
        r#"animate values=(x) attributeName="href" { }"#,
        r#"animate attributeName="href" values=[x] { }"#,
        r#"animate attributeName="href" values={ "/a;" (x) } { }"#,
        r#"animate attributeName="href" from="/a" to=(x) { }"#,
        r#"ANIMATE attributename="HREF" VALUES=(x) { }"#,
        r#"animate attributeName=[x] from=(y) { }"#,
        r#"animate attributeName={ @if x { "href" } @else { "opacity" } } to=(y) { }"#,
    ] {
        let diagnostics = checked(source);
        assert_eq!(diagnostics.len(), 1, "{source:?}: {diagnostics:?}");
    }
}

#[test]
fn url_attributes_check_literal_schemes() {
    assert_ok(r#"a href="/books" { }"#);
    assert_ok(r#"a href="https://example.org" { }"#);
    assert_ok(r##"a href="#top" { }"##);
    assert_ok(r#"a href="mailto:shop@example.org" { }"#);
    assert_ok(r#"form action="/save" { }"#);
    assert_ok(r#"a href=(x) { }"#);
    assert_ok(r#"a href=[x] { }"#);
    assert_ok(r#"a href={ "/a" (x) } { }"#);
    assert_ok(r#"a href={ "/a" "b" } { }"#);
    assert_ok(r#"a href="my file.html" { }"#);
    assert_ok(r#"a "href"="javascript:x" { }"#);
    assert_ok(r#"a title="javascript:x" { }"#);
    assert_ok(r#"a poster="data:x" { }"#);
    assert_ok(r#"a href { }"#);
    let diagnostic = assert_one(
        r#"a href="javascript:void(0)" { }"#,
        "`href` takes a URL with the scheme `http`, `https`, `mailto` or `tel`, or a relative URL: \
         \"javascript:void(0)\" is not allowed",
    );
    assert_eq!(diagnostic.help.len(), 2);
    for source in [
        r#"a HREF="JaVaScRiPt:x" { }"#,
        r#"a href=" javascript:x" { }"#,
        r#"a href="java\tscript:x" { }"#,
        r#"a href={ "java" "script:x" } { }"#,
        r#"iframe src="data:text/html,x" { }"#,
        r#"form action="vbscript:x" { }"#,
        r#"button formaction="about:blank" { }"#,
        r#"svg { a xlink:href="javascript:x" { } }"#,
    ] {
        let diagnostics = checked(source);
        assert_eq!(diagnostics.len(), 1, "{source:?}: {diagnostics:?}");
    }
}

#[test]
fn raw_text_elements_have_an_end_tag() {
    let diagnostic = assert_one(
        r#"p {} script src="/app.js";"#,
        "`script` with `;` has no end tag: the rest of the page would be in it",
    );
    assert_eq!(range(&diagnostic), 5..11);
    assert_one(
        "@if x { STYLE; }",
        "`STYLE` with `;` has no end tag: the rest of the page would be in it",
    );
    assert_ok(r#"script src="/app.js" {} style {} br;"#);
}

#[test]
fn raw_text_literals() {
    let diagnostic = assert_one(
        r#"script { "a" "x</SCRIPT>" }"#,
        "`</script` can end the element",
    );
    assert_eq!(range(&diagnostic), 13..25);
    assert_eq!(
        diagnostic.help,
        [
            r#"in a JavaScript, JSON or CSS string write `<\/script` (`<\\/script` in a plain Rust string)"#
        ]
    );
    assert_one(
        r#"script { @if x { "<!--" } }"#,
        "`<!--` in a `script` can hide its end tag",
    );
    assert_one(
        r#"p { style { "</style" } }"#,
        "`</style` can end the element",
    );
    for source in [
        r#"p { "</script>" }"#,
        r#"style { "<!-- <script>" }"#,
        r#"script { "x.replace(/</g, '<p></p>')" }"#,
        r#"script { p title="</script>" { "</script>" } }"#,
        r#"svg { style { "</style>" } }"#,
    ] {
        assert_ok(source);
    }
}

/// A negative number is a literal to the check, like the number without its `-`.
#[test]
fn a_negative_number_is_checked_as_a_literal() {
    for value in ["2", "-2", "- /* c */ 2", "-2.5"] {
        for (template, message) in [
            ("p onclick=VALUE;", None),
            ("a href=VALUE { }", None),
            (r#"set attributeName="href" to=VALUE;"#, None),
            (r#"animate attributeName="href" values=VALUE;"#, None),
            (r#"set attributeName="href" to={ "a" VALUE };"#, None),
            (r#"set attributeName={ "hr" VALUE } to=(x);"#, None),
            ("label for=VALUE { }", Some("`for` takes an id")),
            ("script { VALUE }", None),
            (r#"style { "a" @if x { VALUE } }"#, None),
            ("script src=VALUE { }", None),
            (
                r#"script { VALUE "</script" }"#,
                Some("`</script` can end the element"),
            ),
        ] {
            let source = template.replace("VALUE", value);
            let parsed = parse_str(&source).expect("test input lexes");
            assert_eq!(parsed.diagnostics.len(), 1, "{source:?}");
            assert!(
                parsed.diagnostics[0]
                    .message
                    .starts_with("literal must be double-quoted"),
                "{source:?}: {:?}",
                parsed.diagnostics
            );
            let checked = check(&parsed.template, &CheckOptions::default());
            let messages: Vec<&str> = checked.iter().map(|d| d.message.as_str()).collect();
            assert_eq!(messages, Vec::from_iter(message), "{source:?}");
        }
    }
}

/// Rust lexes `"a"b` as one literal; the `b` would be lost.
#[test]
fn string_suffixes_are_errors() {
    const ATTRIBUTE: Option<&str> = Some("attribute");
    const ELEMENT: Option<&str> = Some("element");
    for (source, word) in [
        (r#"p "a"b="t" { }"#, ATTRIBUTE),
        (r#"p x-"a"b="t" { }"#, ATTRIBUTE),
        (r#"p "a"b[on] { }"#, ATTRIBUTE),
        (r#"p "a"b=#x { }"#, ATTRIBUTE),
        (r#"x-"a"b { }"#, ATTRIBUTE),
        (r#"p title="a"b { }"#, ATTRIBUTE),
        (r#"p title={ "a"b (x) } { }"#, None),
        (r#"p title={ @if x { "a"b } @else { "c" } } { }"#, None),
        (r#"p."a"b { }"#, ATTRIBUTE),
        (r#"p."a"b[on] { }"#, ATTRIBUTE),
        (r#"p.{ "a"b } { }"#, None),
        (r#"p # "a"b { }"#, ATTRIBUTE),
        (r#"p #{ "a"b } { }"#, None),
        (r#"label for=# "a"b { }"#, ATTRIBUTE),
        (r#"p aria-labelledby=(# "a"b #c) { }"#, None),
        (r#"p aria-labelledby=(#c # "a"b) { }"#, None),
        (r#"p."a"b.c { }"#, None),
        (r#"p # "a"b.c { }"#, None),
        (r#"x-"a"b.c { }"#, None),
        (r#"p."a"b title="t" { }"#, ATTRIBUTE),
        (r#""a"b"#, None),
        (r#"p { "a"b (x) }"#, None),
        (r#"p { "a"b.c { } }"#, ELEMENT),
        (r#"p { "a"b { "c" } }"#, ELEMENT),
        (r#"@for x in xs { "a"b }"#, None),
        (r#"@match x { _ => "a"b }"#, None),
        (r#"script { "a"b }"#, None),
        (r#"script { p title="a"b { } }"#, ATTRIBUTE),
    ] {
        let diagnostic = assert_one(
            source,
            r#"a string literal takes no suffix: Rust reads `"a"b` as one string literal"#,
        );
        let mut help = vec!["remove `b`".to_owned()];
        help.extend(word.map(|word| {
            format!("if `b` is an {word} of its own, write a space before it: `\"a\" b`")
        }));
        assert_eq!(diagnostic.help, help, "{source}");
        assert_eq!(&source[range(&diagnostic)], r#""a"b"#, "{source}");
    }
}

/// `id`, `class` and the id references without a value are errors, Rust keywords in text and
/// `script;` too.
#[test]
fn string_suffix_help_offers_only_words_that_compile() {
    for (template, word) in [
        (r#"p title="a"WORD { }"#, "class"),
        (r#"p title="a"WORD { }"#, "id"),
        (r#"p title="a"WORD { }"#, "for"),
        (r#"p title="a"WORD { }"#, "list"),
        (r#"p { "a"WORD { "b" } }"#, "if"),
        (r#"p { "a"WORD { "b" } }"#, "script"),
    ] {
        let diagnostic = assert_one(
            &template.replace("WORD", word),
            &format!(
                "a string literal takes no suffix: Rust reads `\"a\"{word}` as one string literal"
            ),
        );
        assert_eq!(diagnostic.help, [format!("remove `{word}`")]);
    }
}

/// The parse of the element fails after the literal, at what belongs to the glued word.
#[test]
fn string_suffixes_before_the_rest_of_an_attribute_are_reported() {
    for (template, word) in [
        (r#"p title="a"WORD=(y) {}"#, "class"),
        (r#"p title="a"WORD="y" {}"#, "id"),
        (r#"p title="a"WORD=#y {}"#, "for"),
        (r#"p."a"WORD="y" {}"#, "title"),
        (r##"p # "a"WORD="y" {}"##, "title"),
        (r#"p title="a"WORD-x="y" {}"#, "data"),
        (r#"p title="a"WORD:lang="y" {}"#, "xml"),
        (r#"p title="a"WORD[on] {}"#, "hidden"),
        (r#"div { p title="a"WORD=(y) {} }"#, "class"),
        (r#"@match x { _ => p title="a"WORD=(y) {} }"#, "class"),
        (
            r#"@match x { _ => p title="a"WORD=(y) data-init=js!{ $a = 1 } { "b" } }"#,
            "class",
        ),
        (
            r#"@match x { _ => br title="a"WORD=(y) data-init=js!{ $a = 1 }; }"#,
            "class",
        ),
        (
            r#"@match x { A => p title="a"WORD=(y) {}, B => { "b" } }"#,
            "class",
        ),
    ] {
        let source = template.replace("WORD", word);
        let parsed = locksley_syntax::parse_str(&source).unwrap();
        assert_eq!(locksley_syntax::print(&parsed.template), source);
        let [diagnostic] = &parsed.diagnostics[..] else {
            panic!("{source}: {:?}", parsed.diagnostics);
        };
        assert_eq!(
            diagnostic.message,
            format!(
                "a string literal takes no suffix: Rust reads `\"a\"{word}` as one string literal"
            )
        );
        assert_eq!(
            diagnostic.help,
            [format!(
                "if `{word}` is an attribute of its own, write a space before it: `\"a\" {word}`"
            )],
            "{template}"
        );
    }
}

/// The recovery in a match arm ends at the arm's comma, so the next arm is still parsed.
#[test]
fn a_string_suffix_in_a_match_arm_leaves_the_next_arm() {
    let source = r#"@match x { A => br title="a"b=(y), B => p title="c"d=(y) {} }"#;
    let parsed = locksley_syntax::parse_str(source).unwrap();
    assert_eq!(locksley_syntax::print(&parsed.template), source);
    let messages: Vec<&str> = parsed
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            r#"a string literal takes no suffix: Rust reads `"a"b` as one string literal"#,
            r#"a string literal takes no suffix: Rust reads `"c"d` as one string literal"#,
        ]
    );
}

/// Where nothing continues an attribute, or the literal is Rust code of a control flow
/// head, the error of the parse stands.
#[test]
fn other_parse_errors_after_a_suffixed_string_are_kept() {
    for source in [
        r#"div { p title="a"b }"#,
        r#"p title="a"b, {}"#,
        r#"@match x { _ => p title="a"b }"#,
        r#"p title=@if x == "a"b; {}"#,
        r#"@if x == "a"b"#,
    ] {
        let parsed = locksley_syntax::parse_str(source).unwrap();
        assert!(!parsed.diagnostics.is_empty(), "{source}");
        for diagnostic in &parsed.diagnostics {
            assert!(
                !diagnostic.message.contains("suffix"),
                "{source}: {}",
                diagnostic.message
            );
        }
    }
}

#[test]
fn string_suffix_messages_shorten_long_strings() {
    let diagnostic = assert_one(
        r#"p { "a sentence that is too long to repeat"b { } }"#,
        r#"a string literal takes no suffix: Rust reads `".."b` as one string literal"#,
    );
    assert_eq!(
        diagnostic.help[1],
        r#"if `b` is an element of its own, write a space before it: `".." b`"#
    );
    assert_one(
        r##"p { r#"a"#b }"##,
        r##"a string literal takes no suffix: Rust reads `r#"a"#b` as one string literal"##,
    );
}
