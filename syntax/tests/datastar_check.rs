//! The Datastar rules of the check pass (`CheckOptions::datastar`). With the option off
//! (`CheckOptions::default()`), the same templates have no check errors.

use locksley_syntax::{
    Diagnostic,
    check::{CheckOptions, check},
    datastar::{HARMLESS_PROPERTIES, property_name},
    names::URL_ATTRIBUTES,
    parse_str,
};

const DATASTAR: CheckOptions = CheckOptions { datastar: true };

/// Parses `source` (which must parse cleanly) and returns the check's diagnostics.
fn checked(source: &str, options: &CheckOptions) -> Vec<Diagnostic> {
    let parsed = parse_str(source).expect("test input lexes");
    assert!(
        parsed.diagnostics.is_empty(),
        "parse errors in {source:?}: {:?}",
        parsed.diagnostics
    );
    check(&parsed.template, options)
}

fn assert_ok(source: &str) {
    let diagnostics = checked(source, &DATASTAR);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics for {source:?}: {diagnostics:?}"
    );
}

/// Asserts exactly one diagnostic with `message` (with the option on) and none with the
/// option off, and returns the diagnostic.
fn assert_one(source: &str, message: &str) -> Diagnostic {
    let mut diagnostics = checked(source, &DATASTAR);
    assert_eq!(diagnostics.len(), 1, "{source:?}: {diagnostics:?}");
    let diagnostic = diagnostics.remove(0);
    assert_eq!(diagnostic.message, message, "{source:?}");
    assert!(!diagnostic.help.is_empty(), "{source:?}: no help");
    let off = checked(source, &CheckOptions::default());
    assert!(off.is_empty(), "{source:?} without the option: {off:?}");
    diagnostic
}

/// The source text a diagnostic covers.
fn covered<'a>(source: &'a str, diagnostic: &Diagnostic) -> &'a str {
    &source[diagnostic.span.byte_range().start..diagnostic.end_span.byte_range().end]
}

#[test]
fn valid_datastar_attributes() {
    for source in [
        "button data-on:click=(e) { }",
        "p data-show=(e) { }",
        "input data-bind=(n);",
        "div data-signals=(s) { }",
        "input data-on:input__debounce.300ms.leading=(e);",
        "div data-ignore { }",
        "div data-ignore__self { }",
        "input data-bind:title;",
        "button data-on:click=[maybe] { }",
        "button data-on:click__debounce.500ms=(e) { }",
        "div data-on:keydown__window=(e) { }",
        "div data-on:my-event__case.camel__once=(e) { }",
        "div data-on:click__throttle.1s.noleading.trailing__prevent__stop=(e) { }",
        "div data-on-intersect__threshold.25__once=(e) { }",
        "div data-on-intersect__half__exit__viewtransition=(e) { }",
        "div data-on-interval__duration.500ms.leading=(e) { }",
        "div data-init__delay.100=(e) { }",
        "input data-bind__prop.value__event.change.input=(n);",
        "div data-signals:open=(e) { }",
        "div data-signals:my-key__case.camel__ifmissing=(e) { }",
        "div data-signals__ifmissing=(s) { }",
        "div data-json-signals { }",
        "pre data-json-signals__terse=(e) { }",
        "div data-style:--menu-x=(e) { }",
        "div data-attr:aria-expanded=(e) { }",
        "div data-class:hidden__case.kebab=(e) { }",
        "div data-indicator:loading { }",
        "dialog data-ref:dialog { }",
        "div data-ignore-morph { }",
        "details data-preserve-attr=\"open\" { }",
        "details data-preserve-attr=(names) { }",
        "html data-nonce=(nonce) { }",
        "div data-on-signal-patch=(e) data-on-signal-patch-filter=(f) { }",
        "div data-ignore[skip] { }",
        "p.card data-ignore__self { }",
    ] {
        assert_ok(source);
    }
}

#[test]
fn dash_plugins_written_with_a_colon() {
    let source = "div data-on:interval__duration.5s=(e) { }";
    let diagnostic = assert_one(
        source,
        "`data-on:interval` listens to a DOM event named `interval`, which never fires; \
         Datastar's `interval` is the attribute `data-on-interval`",
    );
    // `interval__duration` is one Rust identifier, so the span ends after it.
    assert_eq!(covered(source, &diagnostic), "data-on:interval__duration");
    assert_eq!(
        diagnostic.help,
        [
            "write `data-on-interval__duration.5s=js!{ .. }`",
            "for an event of your own with that name, quote the attribute name: \
             `\"data-on:interval__duration.5s\"=(..)` (unchecked)",
        ]
    );
    // Every `on-` plugin of the table; modifiers it does not have are dropped, and so are all
    // of them when one has a bad tag.
    for (source, fixed) in [
        (
            "div data-on:interval=js!{ $x = 1 } { }",
            "data-on-interval=js!{ .. }",
        ),
        (
            "div data-on:intersect__once__window=(e) { }",
            "data-on-intersect__once=js!{ .. }",
        ),
        (
            "div data-on:interval__duration.fast=(e) { }",
            "data-on-interval=js!{ .. }",
        ),
        (
            "div data-on:signal-patch=(e) { }",
            "data-on-signal-patch=js!{ .. }",
        ),
        (
            "div data-on:signal-patch-filter=(e) { }",
            "data-on-signal-patch-filter=js!{ include = [$name] }",
        ),
        // A `__case` that leaves the event name as it is.
        (
            "div data-on:interval__case.camel=(e) { }",
            "data-on-interval=js!{ .. }",
        ),
        (
            "div data-on:signal-patch__case.kebab=(e) { }",
            "data-on-signal-patch=js!{ .. }",
        ),
        // Upper case and quoted parts: this error, not one that leads to it.
        (
            "div data-On:Intersect__once=(e) { }",
            "data-on-intersect__once=js!{ .. }",
        ),
        (
            "div data-on::interval__duration.5s=(e) { }",
            "data-on-interval__duration.5s=js!{ .. }",
        ),
        (
            r#"div data-on:"interval"=(e) { }"#,
            "data-on-interval=js!{ .. }",
        ),
        (
            r#"div "data-on":interval=(e) { }"#,
            "data-on-interval=js!{ .. }",
        ),
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert_eq!(diagnostics[0].help[0], format!("write `{fixed}`"));
    }
    for source in [
        // The quoted escape hatch, for an event of the app.
        r#"div "data-on:interval"=(e) { }"#,
        // `__case` makes the event name `signalPatch`.
        "div data-on:signal-patch__case.camel=(e) { }",
        "div data-on:interval__case.pascal=(e) { }",
        // A key that is not an event, though `on-signal-patch-filter` is a plugin.
        "div data-on-signal-patch:filter=(e) { }",
        "div data-on:intervals=(e) { }",
    ] {
        assert_ok(source);
    }
}

#[test]
fn the_nonce_is_read_from_html_only() {
    let message = "Datastar reads `data-nonce` only from `<html>`";
    let source = "body data-nonce=(nonce) { }";
    let diagnostic = assert_one(source, message);
    assert_eq!(covered(source, &diagnostic), "data-nonce");
    assert_eq!(
        diagnostic.help,
        ["write it on the page's root element: `html data-nonce=(nonce)`"]
    );
    // An element without a name is a `div`; `script` has a `nonce` of its own.
    assert_one(".page data-nonce=(nonce) { }", message);
    assert_one("html { head { script data-nonce=(nonce) { } } }", message);
    assert_one(
        "@if a { html data-nonce=(nonce) { } } @else { body data-nonce=(nonce) { } }",
        message,
    );
    assert_ok("html lang=\"en\" data-nonce=[nonce] { }");
    assert_ok("script nonce=(nonce) { }");
    assert_ok(r#"div "data-nonce"=(nonce) { }"#);
}

#[test]
fn quoted_names_are_not_checked() {
    assert_ok(r#"html "data-theme"="dark" { }"#);
    assert_ok(r#"div "data-x"=(v) "data-on:click"="raw" { }"#);
}

#[test]
fn suggestions_drop_a_key_the_attribute_does_not_take() {
    // `text` takes no key and no modifiers: both are dropped.
    let diagnostic = assert_one(
        "p data-txt:x__once=(e) { }",
        "unknown Datastar attribute `data-txt`",
    );
    assert_eq!(diagnostic.help[0], "did you mean `data-text`?");
    let diagnostic = assert_one(
        "p data-clas:hidden=(e) { }",
        "unknown Datastar attribute `data-clas`",
    );
    assert_eq!(diagnostic.help[0], "did you mean `data-class:hidden`?");
}

/// The first help of the only diagnostic for `source` (an unknown name).
fn suggestion(source: &str) -> String {
    let diagnostic = assert_one(source, &checked(source, &DATASTAR)[0].message.clone());
    diagnostic.help[0].clone()
}

#[test]
fn suggestions_prefer_a_close_name_and_pass_the_checks() {
    // The edit distance comes first; the `-` for `:` rule only when it finds nothing.
    assert_eq!(
        suggestion("div data-on-intersct=(e) { }"),
        "did you mean `data-on-intersect`?"
    );
    assert_eq!(
        suggestion("div data-on-intervl__duration.1s=(e) { }"),
        "did you mean `data-on-interval__duration.1s`?"
    );
    assert_eq!(
        suggestion("div data-on-signal-patch-filtr=(e) { }"),
        "did you mean `data-on-signal-patch-filter`?"
    );
    assert_eq!(
        suggestion("button data-on-click__once=(e) { }"),
        "did you mean `data-on:click__once`?"
    );
    // Only the modifiers the suggested attribute has are kept.
    assert_eq!(
        suggestion("div data-on-intersct__once__window=(e) { }"),
        "did you mean `data-on-intersect__once`?"
    );
    // A suggestion that would still fail its own checks is not offered: `on` needs a key
    // (`data-onn`), a bad tag stays bad (`__debounce.fast`).
    for source in [
        "button data-onn=(e) { }",
        "div data-on-intersct__debounce.fast=(e) { }",
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert!(
            diagnostics[0]
                .message
                .starts_with("unknown Datastar attribute")
        );
        assert_eq!(diagnostics[0].help.len(), 1, "{source}: {diagnostics:?}");
        assert!(
            diagnostics[0].help[0].starts_with("a data attribute that is not Datastar's"),
            "{source}: {diagnostics:?}"
        );
    }
}

#[test]
fn uppercase_unknown_names_suggest_the_lowercase_attribute() {
    let diagnostic = assert_one(
        "p data-Txt=(e) { }",
        "attribute names are lowercase in the browser (`data-Txt` defines `data-txt`)",
    );
    assert_eq!(
        diagnostic.help,
        ["did you mean `data-text`? (attribute names are lowercase)"]
    );
    // No close name: the quoted escape hatch, not the (still unknown) lowercase name.
    let diagnostic = assert_one(
        "p data-Foo=(e) { }",
        "attribute names are lowercase in the browser (`data-Foo` defines `data-foo`)",
    );
    assert_eq!(
        diagnostic.help,
        ["a data attribute that is not Datastar's is written quoted: `\"data-Foo\"=(..)`"]
    );
    let diagnostic = assert_one(
        "p DATA-FOO=(e) { }",
        "attribute names are lowercase in the browser (`DATA-FOO` defines `data-foo`)",
    );
    assert_eq!(
        diagnostic.help,
        ["a data attribute that is not Datastar's is written quoted: `\"DATA-FOO\"=(..)`"]
    );
}

#[test]
fn uppercase_keys_used_as_written_suggest_kebab_case() {
    let diagnostic = assert_one(
        "div data-style:backgroundColor=(e) { }",
        "attribute names are lowercase in the browser (`data-style:backgroundColor` defines \
         `data-style:backgroundcolor`)",
    );
    assert_eq!(
        diagnostic.help,
        ["CSS properties are kebab-case: `data-style:background-color`"]
    );
    let diagnostic = assert_one(
        "div data-attr:ariaLabel=(e) { }",
        "attribute names are lowercase in the browser (`data-attr:ariaLabel` defines \
         `data-attr:arialabel`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            "for a case-sensitive name such as `viewBox`, use the object form: \
             `data-attr=(expr)`",
            "otherwise attribute names are kebab-case: `data-attr:aria-label`",
        ]
    );
    // A custom property is case-sensitive, and neither form can set one with upper case
    // (the object form lowercases keys with `ge`): kebab-case.
    let diagnostic = assert_one(
        "div data-style:--menuX=(e) { }",
        "attribute names are lowercase in the browser (`data-style:--menuX` defines \
         `data-style:--menux`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            "custom properties are case-sensitive, and Datastar cannot set one with upper \
          case: name it in kebab-case, `data-style:--menu-x`"
        ]
    );
}

#[test]
fn uppercase_helps_name_the_converted_key_and_kebab_prop_tags() {
    let diagnostic = assert_one(
        "div data-signals:my-Key=(e) { }",
        "attribute names are lowercase in the browser (`data-signals:my-Key` defines \
         `data-signals:my-key`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write the key in kebab-case: `data-signals:my-key` (camelCase is the default for \
          `data-signals`, so it defines `myKey`)"
        ]
    );
    let diagnostic = assert_one(
        "div data-on:KeyDown=(e) { }",
        "attribute names are lowercase in the browser (`data-on:KeyDown` defines \
         `data-on:keydown`)",
    );
    assert_eq!(
        diagnostic.help[1],
        "for a custom PascalCase event `KeyDown`, write the key in kebab-case with \
         `__case.pascal`: `data-on:key-down__case.pascal`"
    );
    // The bundle converts a kebab-case `__prop` name to camelCase (`Nt`).
    let diagnostic = assert_one(
        "input data-bind__prop.valueAsNumber=(n);",
        "attribute names are lowercase in the browser (`data-bind__prop.valueAsNumber` \
         defines `data-bind__prop.valueasnumber`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write `data-bind__prop.value-as-number` (`__prop` names are kebab-case; Datastar \
          converts them to camelCase)"
        ]
    );
}

#[test]
fn uppercase_helps_without_a_valid_name_fall_back() {
    for source in [
        "button data-On=(e) { }",
        "p data-Show:x=(e) { }",
        "div data-signals:myKey__bogus=(e) { }",
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].help[0], "write the name in lower case",
            "{source}"
        );
        assert!(
            diagnostics[0].help[1].starts_with("a data attribute that is not Datastar's"),
            "{source}"
        );
    }
}

#[test]
fn quoted_parts_suggest_only_valid_names() {
    for source in [
        r#"p data-show:"x"=(e) { }"#,
        r#"button data-on:"click__debounce"=(e) { }"#,
        r#"button data-"on"=(e) { }"#,
    ] {
        assert_one(source, "a Datastar name cannot have quoted parts");
    }
}

#[test]
fn value_helps_keep_the_key() {
    let diagnostic = assert_one(
        r#"button data-on:click="x" { }"#,
        "Datastar values are typed: `data-on` takes `js!{ .. }`, not a string literal",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write the value with `js!`: `data-on:click=js!{ .. }`, \
             or splice a `Js` value built with `js!`",
            "for a non-Datastar attribute, quote the name: `\"data-on:click\"=..`",
        ]
    );
    let diagnostic = assert_one(
        r#"div data-signals:open="x" { }"#,
        "Datastar values are typed: `data-signals` takes `js!{ .. }`, not a string literal",
    );
    assert_eq!(
        diagnostic.help[0],
        "write the value with `js!`: `data-signals:open=js!{ .. }`, \
         or splice a `Js` value built with `js!`"
    );
    let diagnostic = assert_one(
        r#"button data-on:click={ "a" } { }"#,
        "`data-on` takes `js!{ .. }`, a spliced value `(expr)` or `[option]`",
    );
    assert_eq!(
        diagnostic.help,
        ["write the value with `js!`: `data-on:click=js!{ .. }`, \
             or splice a `Js` value built with `js!`"]
    );
    // Not a valid name (a bad modifier): no concrete name in the help.
    let diagnostics = checked(r#"button data-on:click__bogus="x" { }"#, &DATASTAR);
    let value = diagnostics
        .iter()
        .find(|d| d.message.starts_with("Datastar values are typed"))
        .expect("the value error");
    assert_eq!(
        value.help[0],
        "write the value with `js!`: `=js!{ .. }`, \
         or splice a `Js` value built with `js!`"
    );
}

#[test]
fn missing_values_without_a_valid_name() {
    let diagnostics = checked("button data-on { }", &DATASTAR);
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "`data-on` needs a key: `data-on:click`",
            "`data-on` needs a value"
        ]
    );
    assert_eq!(
        diagnostics[1].help,
        ["write a value: `=js!{ .. }` or `=[option]`"]
    );
}

#[test]
fn id_reference_values_on_datastar_attributes_offer_the_splice() {
    // On an attribute that takes no value: only the id-reference error.
    let diagnostics = checked("div data-ignore=#x { }", &DATASTAR);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(
        diagnostics[0]
            .message
            .starts_with("id references (`#name`, `(#a #b)`) are only for id-reference attributes"),
        "{diagnostics:?}"
    );
    let diagnostics = checked("p data-show=#x { }", &DATASTAR);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].help,
        [
            "Datastar values are `js!` values or splices: `data-show=js!{ .. }`, `data-show=(value)` \
          or `data-show=[option]`"
        ]
    );
    let diagnostics = checked("input data-bind=#x;", &DATASTAR);
    assert_eq!(
        diagnostics[0].help,
        ["Datastar values are splices: `data-bind=$name` or `data-bind=[option]`"]
    );
    // Without the option: the help of the ordering error.
    let diagnostics = checked("p data-show=#x { }", &CheckOptions::default());
    assert!(
        diagnostics[0].help[0].contains("write a string"),
        "{diagnostics:?}"
    );
}

/// Every backticked `data-..` name in a help, cut at `=` or `[`.
fn help_names(diagnostics: &[Diagnostic]) -> Vec<String> {
    let mut names = Vec::new();
    for help in diagnostics.iter().flat_map(|d| d.help.iter()) {
        for (index, piece) in help.split('`').enumerate() {
            if index % 2 == 1 && piece.starts_with("data-") {
                let end = piece.find(['=', '[']).unwrap_or(piece.len());
                names.push(piece[..end].to_owned());
            }
        }
    }
    names
}

#[test]
fn every_concrete_name_in_a_help_is_valid() {
    let sources = [
        "p data-txt=(e) { }",
        "p data-txt:x__once=(e) { }",
        "button data-on-click__once=(e) { }",
        "div data-on-intersct__once__window=(e) { }",
        "button data-on=(e) { }",
        "button data-on { }",
        "p data-show:x=(e) { }",
        "p data-show:x__once=(e) { }",
        "p data-show__once=(e) { }",
        "button data-on:click__debounse.300ms=(e) { }",
        "button data-on:click__debounce=(e) { }",
        "button data-on:click__debounce.300ms.fast=(e) { }",
        "div data-signals__case.camel=(s) { }",
        "div data-signals:my-key__case.upper=(e) { }",
        "button data-on:click__once.300ms=(e) { }",
        "div data-on:keyDown=(e) { }",
        "div data-on:KeyDown__once=(e) { }",
        "div data-signals:myKey__ifmissing=(e) { }",
        "div data-signals:MyKey=(e) { }",
        "div data-signals:myKey__case.camel=(e) { }",
        "div data-class:isOpen=(e) { }",
        "div data-style:backgroundColor=(e) { }",
        "div data-style:--menuX=(e) { }",
        "div data-attr:viewBox=(e) { }",
        "input data-bind__prop.valueAsNumber=(n);",
        "div data-bind:url__prop.innerHTML { }",
        "a data-bind:myUrl__prop.href { }",
        "a data-bind:url__prop.href { }",
        "a data-bind__prop.href=(n) { }",
        "a data-bind:url__prop.href.value { }",
        "a data-bnd:url__prop.href { }",
        "input data-bind:n__prop.valueasnumber;",
        "p data-Txt=(e) { }",
        "p DATA-show=(e) { }",
        "button data-On=(e) { }",
        r#"button data-on:"click__debounce.500ms"=(e) { }"#,
        r#"p data-show:"x"=(e) { }"#,
        r#"p data-show="$open" { }"#,
        r#"button data-on:click="x" { }"#,
        r#"button data-on:click__bogus="x" { }"#,
        r#"div data-signals:open="x" { }"#,
        r#"html data-nonce="abc" { }"#,
        r#"p data-show={ "a" } { }"#,
        "p data-show { }",
        "button data-on:click { }",
        "button data-on:click__once { }",
        "input data-bind;",
        "div data-ignore=(x) { }",
        "input data-bind:title=(n);",
        "p data-show=#x { }",
        "div data-signals:__ifmissing=(s) { }",
        "button data-on:__once=(e) { }",
        "input data-bind:email=(n);",
        "button data-on:click__debounse=(e) { }",
        "div DATA-ON:CLICK=(e) { }",
        "button data-on:click.x=(e) { }",
        "div data-ignore__self=(x) { }",
        "button data-on::click=(e) { }",
        "div data-signals { }",
        "div data-on:interval=(e) { }",
        "div data-on:Interval=(e) { }",
        "div data-on::interval=(e) { }",
        "div data-on:intersect.x=(e) { }",
        "div data-on:intersect__once.x__half=(e) { }",
        "body data-nonce=(n) { }",
    ];
    for source in sources {
        let diagnostics = checked(source, &DATASTAR);
        assert!(!diagnostics.is_empty(), "{source}: no diagnostics");
        for name in help_names(&diagnostics) {
            // On `html`, the only element that takes `data-nonce`.
            let ok = [
                format!("html {name} {{ }}"),
                format!("html {name}=(e) {{ }}"),
            ]
            .iter()
            .any(|template| checked(template, &DATASTAR).is_empty());
            assert!(
                ok,
                "{source}: help names `{name}`, which is not a valid name"
            );
        }
    }
}

#[test]
fn unknown_names_suggest_a_close_one() {
    let source = "p data-txt=(e) { }";
    let diagnostic = assert_one(source, "unknown Datastar attribute `data-txt`");
    assert_eq!(
        diagnostic.help,
        [
            "did you mean `data-text`?",
            "a data attribute that is not Datastar's is written quoted: `\"data-txt\"=(..)`",
        ]
    );
    assert_eq!(covered(source, &diagnostic), "txt");

    let diagnostic = assert_one(
        "button data-on-click=(e) { }",
        "unknown Datastar attribute `data-on-click`",
    );
    assert_eq!(diagnostic.help[0], "did you mean `data-on:click`?");

    let diagnostic = assert_one(
        "button data-on-click__once=(e) { }",
        "unknown Datastar attribute `data-on-click`",
    );
    assert_eq!(diagnostic.help[0], "did you mean `data-on:click__once`?");

    let diagnostic = assert_one(
        "p data-foo=(e) { }",
        "unknown Datastar attribute `data-foo`",
    );
    assert_eq!(diagnostic.help.len(), 1, "{diagnostic:?}");
}

#[test]
fn key_rules() {
    let source = "button data-on=(e) { }";
    let diagnostic = assert_one(source, "`data-on` needs a key: `data-on:click`");
    assert_eq!(covered(source, &diagnostic), "data-on");

    let source = "p data-show:x=(e) { }";
    let diagnostic = assert_one(source, "`data-show` takes no key");
    assert_eq!(diagnostic.help, ["write `data-show=js!{ .. }`"]);
    assert_eq!(covered(source, &diagnostic), ":x");

    assert_one("p data-init:x=(e) { }", "`data-init` takes no key");
}

#[test]
fn unknown_modifiers() {
    let source = "button data-on:click__debounse.300ms=(e) { }";
    let diagnostic = assert_one(source, "`__debounse` is not a modifier of `data-on`");
    assert_eq!(diagnostic.help[0], "did you mean `__debounce`?");
    assert_eq!(
        diagnostic.help[1],
        "valid modifiers: once, passive, capture, case, delay, debounce, throttle, \
         viewtransition, window, document, outside, prevent, stop"
    );
    // The modifier is inside the ident `click__debounse`.
    assert_eq!(covered(source, &diagnostic), "click__debounse");
}

#[test]
fn modifiers_on_an_attribute_without_any() {
    let diagnostic = assert_one(
        "p data-show__once=(e) { }",
        "`data-show` takes no modifiers",
    );
    assert_eq!(diagnostic.help, ["remove them: `data-show`"]);
}

#[test]
fn empty_modifiers() {
    for source in [
        "button data-on:click__=(e) { }",
        "button data-on:click____once=(e) { }",
    ] {
        let diagnostic = assert_one(source, "empty modifier after `__`");
        assert!(
            diagnostic.help[0].starts_with("remove the extra `__`, or name a modifier: once,"),
            "{diagnostic:?}"
        );
    }
}

#[test]
fn repeated_flags() {
    let source = "button data-on:click__debounce.300ms.leading.leading=(e) { }";
    let diagnostic = assert_one(source, "`leading` appears twice in `__debounce`");
    assert_eq!(diagnostic.help, ["remove the repeated one", CLASS_HINT]);
    assert_eq!(&source[diagnostic.span.byte_range()], "leading");
    assert_eq!(diagnostic.span.byte_range().start, 45);
}

#[test]
fn without_the_option_a_class_after_a_modifier_attribute_is_part_of_the_name() {
    // The parse rule holds without the feature: `.card` continues the name, and nothing
    // reports it (with the option, "`__self` takes no tags").
    let source = "div data-ignore__self .card { }";
    assert!(checked(source, &CheckOptions::default()).is_empty());
    let parsed = parse_str(source).expect("lexes");
    let Some(locksley_syntax::ast::Markup::Element(element)) =
        parsed.template.markups.markups.first()
    else {
        panic!("expected an element");
    };
    assert_eq!(element.attrs.len(), 1);
    let locksley_syntax::ast::Attribute::Named { name, .. } = &element.attrs[0] else {
        panic!("expected a named attribute");
    };
    assert_eq!(name.to_string(), "data-ignore__self.card");
}

#[test]
fn time_modifiers() {
    assert_one(
        "button data-on:click__debounce=(e) { }",
        "`__debounce` needs a time first: `__debounce.300ms`",
    );
    let source = "button data-on:click__debounce.leading=(e) { }";
    let diagnostic = assert_one(
        source,
        "`__debounce` needs a time first: `__debounce.300ms`",
    );
    assert_eq!(covered(source, &diagnostic), "leading");

    let source = "button data-on:click__debounce.300ms.fast=(e) { }";
    let diagnostic = assert_one(source, "`fast` is not a tag of `__debounce`");
    assert_eq!(
        diagnostic
            .help
            .get(diagnostic.help.len() - 2)
            .map(String::as_str),
        Some("flags after the time: leading, notrailing")
    );
    assert_eq!(covered(source, &diagnostic), "fast");

    let diagnostic = assert_one(
        "button data-on:click__delay.300ms.leading=(e) { }",
        "`leading` is not a tag of `__delay`",
    );
    assert_eq!(diagnostic.help, ["`__delay` takes only a time", CLASS_HINT]);
}

#[test]
fn case_modifier() {
    let valid = "valid tags: camel, kebab, snake, pascal (`__case.camel`)";
    let diagnostic = assert_one(
        "div data-signals:my-key__case.upper=(e) { }",
        "`upper` is not a tag of `__case`",
    );
    assert_eq!(diagnostic.help, [valid, CLASS_HINT]);
    let diagnostic = assert_one(
        "div data-signals:my-key__case=(e) { }",
        "`__case` needs a tag",
    );
    // No tag: not a class after the attribute.
    assert_eq!(diagnostic.help, [valid]);
    let diagnostic = assert_one(
        "div data-signals:my-key__case.camel.snake=(e) { }",
        "`__case` takes exactly one tag",
    );
    assert_eq!(diagnostic.help, [valid, CLASS_HINT]);
    let diagnostic = assert_one(
        "div data-signals:my-key__case.camal=(e) { }",
        "`camal` is not a tag of `__case`",
    );
    assert_eq!(diagnostic.help[0], "did you mean `camel`?");
}

#[test]
fn tags_on_a_modifier_without_tags() {
    let source = "button data-on:click__once.300ms=(e) { }";
    let diagnostic = assert_one(source, "`__once` takes no tags");
    assert_eq!(diagnostic.help[1], CLASS_HINT);
    assert_eq!(covered(source, &diagnostic), ".300ms");

    // A class after the attribute is a tag (classes come first).
    let source = "div data-ignore__self .card { }";
    let diagnostic = assert_one(source, "`__self` takes no tags");
    assert_eq!(diagnostic.help[1], CLASS_HINT);
    assert_eq!(covered(source, &diagnostic), ".card");
}

/// The ordering error's message for one misplaced item after `attr`.
fn order_message(item: &str, attr: &str) -> String {
    format!(
        "`{item}` comes after the attribute `{attr}`: an element's `#id` and `.class`es come \
         before its named attributes"
    )
}

#[test]
fn a_class_after_a_datastar_attribute() {
    // After a value, or after a name without `:` or `__`, a `.` is a (misplaced) class:
    // the ordering error, with the option on and off.
    for options in [DATASTAR, CheckOptions::default()] {
        let diagnostics = checked("div data-show=(e) .card { }", &options);
        let [diagnostic] = diagnostics.as_slice() else {
            panic!("expected one diagnostic: {diagnostics:?}");
        };
        assert_eq!(diagnostic.message, order_message(".card", "data-show"));
        assert_eq!(diagnostic.help, ["write `div .card data-show=(e) {}`"]);
    }
    let diagnostics = checked("div data-show .card { }", &DATASTAR);
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "`data-show` needs a value: `data-show=js!{ .. }`",
            order_message(".card", "data-show").as_str(),
        ]
    );
    // After a key, the `.` continues the key.
    let source = "div data-on:click .card=(e) { }";
    let diagnostic = assert_one(source, "`data-on` keys cannot contain `.`: `click.card`");
    assert_eq!(
        diagnostic.help.last().map(String::as_str),
        Some(
            "classes come before attributes, so a `.` after a key continues the key; write a \
             class before the attribute"
        )
    );
    assert_eq!(covered(source, &diagnostic), ".card");
    // Written first, the class is a class.
    assert_ok("div.card data-on:click__debounce.500ms=(e) { }");
    assert_ok("div.card data-ignore__self { }");
}

#[test]
fn number_modifier() {
    for source in [
        "div data-on-intersect__threshold.x=(e) { }",
        "div data-on-intersect__threshold.101=(e) { }",
        "div data-on-intersect__threshold=(e) { }",
        "div data-on-intersect__threshold.25.x=(e) { }",
    ] {
        assert_one(source, "`__threshold` takes a number from 0 to 100");
    }
}

#[test]
fn name_tags() {
    assert_one(
        "input data-bind__prop=(n);",
        "`__prop` needs a name: `__prop.value`",
    );
    // Datastar reads only the first `__prop` tag; `__event` takes a list.
    let diagnostic = assert_one(
        "input data-bind__prop.value.checked=(n);",
        "`__prop` takes exactly one name",
    );
    assert_eq!(
        diagnostic.help,
        ["Datastar reads only the first: `__prop.value`", CLASS_HINT]
    );
    assert_one(
        "input data-bind__event=(n);",
        "`__event` needs one or more names: `__event.value`",
    );
    assert_one(
        "input data-bind__event.5=(n);",
        "`5` is not a name for `__event`",
    );
}

fn kebab(property: &str) -> String {
    property
        .chars()
        .flat_map(|c| {
            c.is_ascii_uppercase()
                .then_some('-')
                .into_iter()
                .chain([c.to_ascii_lowercase()])
        })
        .collect()
}

const PROPERTIES_HELP: &str = "only properties that take any value safely are allowed: \
    https://balduinlandolt.github.io/locksley/reference/datastar.html#properties-data-bind-may-set";

#[test]
fn bind_sets_only_harmless_properties() {
    for property in HARMLESS_PROPERTIES {
        let tag = kebab(property);
        assert_eq!(property_name(&tag), *property);
        assert_ok(&format!("input data-bind:x__prop.{tag};"));
        assert_ok(&format!("input data-bind__prop.{tag}__event.change=(n);"));
    }
    for (tag, property) in [
        ("href", "href"),
        ("src", "src"),
        ("action", "action"),
        ("form-action", "formAction"),
        ("srcdoc", "srcdoc"),
        ("inner-h-t-m-l", "innerHTML"),
        ("text-content", "textContent"),
        // Not `value`: the bundle would set `valUe`.
        ("val-ue", "valUe"),
    ] {
        let source = format!("a data-bind:url__prop.{tag} {{ }}");
        let message =
            format!("`__prop.{tag}` would set the unchecked property `{property}` from a signal");
        let diagnostic = assert_one(&source, &message);
        assert_eq!(covered(&source, &diagnostic), tag);
        if property != "valUe" {
            assert!(!diagnostic.help[0].starts_with("did you mean"), "{tag}");
        }
        assert!(
            diagnostic.help.iter().any(|help| help == PROPERTIES_HELP),
            "{tag}"
        );
        assert!(
            diagnostic.help.contains(&format!(
                "a signal you trust: quote the property, `__prop.\"{tag}\"` (unchecked)"
            )),
            "{tag}: {diagnostic:?}"
        );
        assert_ok(&format!("a data-bind:url__prop.\"{tag}\" {{ }}"));
        assert_ok(&format!("a \"data-bind:url__prop.{tag}\" {{ }}"));
    }
}

const UPPERCASE_HELP: &str =
    "write the name in lower case, the key and the `__prop` name in kebab-case";

#[test]
fn bind_property_helps() {
    for value in ["=(n)", "=[n]"] {
        let diagnostic = assert_one(
            &format!("a data-bind__prop.href{value} {{ }}"),
            "`__prop.href` would set the unchecked property `href` from a signal",
        );
        assert_eq!(
            diagnostic.help,
            [
                PROPERTIES_HELP,
                "a signal you trust: quote the property, `__prop.\"href\"` (unchecked)",
            ]
        );
        assert_ok(&format!("a data-bind__prop.\"href\"{value} {{ }}"));
    }
    let diagnostic = assert_one(
        "x-y data-bind:tags__prop.selected-tags__event.change { }",
        "`__prop.selected-tags` would set the unchecked property `selectedTags` from a signal",
    );
    assert_eq!(
        diagnostic.help[1],
        "a signal you trust: quote the property, `__prop.\"selected-tags\"` at the end of the \
         name (unchecked)"
    );
    let diagnostic = assert_one(
        "input data-bind:n__prop.valueasnumber;",
        "`__prop.valueasnumber` would set the unchecked property `valueasnumber` from a signal",
    );
    assert_eq!(diagnostic.help[0], "did you mean `__prop.value-as-number`?");
    let diagnostic = assert_one(
        "a data-bind:url__prop.href.value { }",
        "`__prop` takes exactly one name",
    );
    assert_eq!(diagnostic.help, [PROPERTIES_HELP, CLASS_HINT]);
    let diagnostic = assert_one(
        "div data-bind:url__prop.innerHTML { }",
        "attribute names are lowercase in the browser (`data-bind:url__prop.innerHTML` defines \
         `data-bind:url__prop.innerhtml`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            UPPERCASE_HELP,
            "a signal you trust: quote the property, `__prop.\"inner-h-t-m-l\"` (unchecked)",
        ]
    );
    for source in [
        "a DATA-bind:url__prop.href { }",
        "a data-bind:url__Prop.href { }",
        "a data-bind:url__prop.HREF { }",
        "a data-bind:myUrl__prop.href { }",
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].help,
            [
                UPPERCASE_HELP,
                "a signal you trust: quote the property, `__prop.\"href\"` (unchecked)",
            ],
            "{source}"
        );
    }
    // `my_-prop` is not a tag, quoted or not.
    let diagnostics = checked("x-y data-bind__prop.My_Prop=(n) { }", &DATASTAR);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].help, [UPPERCASE_HELP]);
    let diagnostics = checked("input data-bind:n__prop.VALUE;", &DATASTAR);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(
        diagnostics[0].help[0].starts_with("write `data-bind:n__prop.value`"),
        "{diagnostics:?}"
    );
    let diagnostics = checked("a data-bnd:url__prop.href { }", &DATASTAR);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(
        !diagnostics[0]
            .help
            .iter()
            .any(|help| help.contains("`data-bind")),
        "{diagnostics:?}"
    );
}

#[test]
fn quoted_properties_keep_the_other_checks() {
    assert_ok(r#"x-y data-bind:my-tags__event.change.input__case.snake__prop."sel-tags" { }"#);
    // `2__prop` is an integer with a suffix to Rust.
    assert_ok(r#"x-y data-bind:item-2__prop."sel-tags" { }"#);
    assert_ok(r#"x-y data-bind:form.2__prop."sel-tags" { }"#);
    assert_ok(r#"x-y data-bind:n__event.x-2__prop."sel-tags" { }"#);
    // White space before the `.` does not make it a class.
    assert_ok(r#"x-y data-bind:my-tags__prop ."sel-tags" { }"#);
    for (source, message) in [
        (
            r#"x-y data-bind:tags__evnt.change__prop."sel-tags" { }"#,
            "`__evnt` is not a modifier of `data-bind`",
        ),
        (
            r#"x-y data-bind:tags__prop."sel_tags" { }"#,
            "`sel_tags` is not a name for `__prop`",
        ),
        (
            r#"x-y data-bind:tags__prop."" { }"#,
            "`` is not a name for `__prop`",
        ),
        (
            r#"x-y data-bind:tags__prop."sel-tags".other { }"#,
            "`__prop` takes exactly one name",
        ),
        (
            r#"x-y data-bind:tags__prop.value__prop."sel-tags" { }"#,
            "`__prop` appears twice",
        ),
        (
            r#"x-y data-bnd:tags__prop."sel-tags" { }"#,
            "unknown Datastar attribute `data-bnd`",
        ),
        (
            r#"x-y data-bind:tags__prop."sel-tags"-x { }"#,
            "a Datastar name cannot have quoted parts",
        ),
        (
            r#"x-y data-bind:tags__prop."sel__event.x" { }"#,
            "a Datastar name cannot have quoted parts",
        ),
        (
            r#"x-y data-bind:tags__event."change" { }"#,
            "write Datastar names unquoted: `data-bind:tags__event.change`",
        ),
        (
            r#"button data-on:click__debounce."300ms"=(e) { }"#,
            "write Datastar names unquoted: `data-on:click__debounce.300ms`",
        ),
    ] {
        assert_one(source, message);
    }
    let diagnostic = assert_one(
        r#"x-y data-bind:tags__prop."sel-tags".other { }"#,
        "`__prop` takes exactly one name",
    );
    assert_eq!(
        diagnostic.help[0],
        "Datastar reads only the first: `__prop.\"sel-tags\"`"
    );
    let diagnostic = assert_one(
        r#"x-y data-bind__prop."sel-tags"="tags" { }"#,
        "Datastar values are typed: `data-bind` takes `SignalName`, not a string literal",
    );
    assert_eq!(
        diagnostic.help,
        [
            "pass a value of a type that implements `locksley::datastar::SignalName`: \
             `data-bind__prop.\"sel-tags\"=$name`",
            "for a non-Datastar attribute, quote the name: `\"data-bind__prop.sel-tags\"=..`",
        ]
    );
    let diagnostics = checked(
        r#"x-y data-bind__prop."sel-tags"=js!{ $tags } { }"#,
        &DATASTAR,
    );
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].help,
        ["write `data-bind__prop.\"sel-tags\"=$name`"]
    );
    for (source, name) in [
        (
            r#"x-y data-bind:tags__prop."selTags" { }"#,
            r#"write `data-bind:tags__prop."sel-tags"`"#,
        ),
        (
            r#"x-y data-bind:myTags__prop."sel-tags" { }"#,
            r#"write the key in kebab-case: `data-bind:my-tags__prop."sel-tags"`"#,
        ),
        (
            r#"x-y data-bind:MyTags__event.change__prop."sel-tags" { }"#,
            "write the key in kebab-case with `__case.pascal`: \
             `data-bind:my-tags__case.pascal__event.change__prop.\"sel-tags\"`",
        ),
        (
            r#"x-y data-bnd:tags__prop."sel-tags" { }"#,
            r#"did you mean `data-bind:tags__prop."sel-tags"`?"#,
        ),
        (
            r#"x-y data-Bnd:tags__prop."sel-tags" { }"#,
            r#"did you mean `data-bind:tags__prop."sel-tags"`?"#,
        ),
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert!(
            diagnostics[0].help[0].starts_with(name),
            "{source}: {diagnostics:?}"
        );
    }
}

/// With and without the option: the suffix would be lost.
#[test]
fn a_quoted_tag_ends_the_name() {
    for (source, literal, help) in [
        (
            r#"x-y data-bind:tags__prop."sel"__event.change { }"#,
            r#""sel"__event"#,
            r#"write the quoted tag last: `data-bind:tags__event.change__prop."sel"`"#,
        ),
        (
            r#"x-y data-bind__prop."sel"__event.change.input=$tags { }"#,
            r#""sel"__event"#,
            r#"write the quoted tag last: `data-bind__event.change.input__prop."sel"`"#,
        ),
        (
            r#"x-y data-bind:tags__prop."sel"abc { }"#,
            r#""sel"abc"#,
            "remove `abc`",
        ),
    ] {
        for options in [DATASTAR, CheckOptions::default()] {
            let diagnostics = checked(source, &options);
            assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
            assert_eq!(
                diagnostics[0].message,
                format!("a quoted tag ends the name: Rust reads `{literal}` as one string literal")
            );
            assert_eq!(diagnostics[0].help, [help], "{source}");
        }
    }
}

/// Only a modifier's first tag can be quoted; elsewhere a quoted class stays a class.
#[test]
fn quoted_classes_after_an_attribute() {
    for source in [
        r#"p data-bind:n ."md:flex" { }"#,
        r#"p data-bind:n__prop.value ."md:flex" { }"#,
        r#"p data-on-intersect__threshold.25=(e) ."md:flex" { }"#,
        r#"p foo__bar ."md:flex" { }"#,
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert!(
            diagnostics[0]
                .message
                .starts_with("`.\"md:flex\"` comes after the attribute"),
            "{source}: {diagnostics:?}"
        );
    }
    let diagnostic = assert_one(
        r#"div data-ignore__self ."md:flex" { }"#,
        "a Datastar name cannot have quoted parts",
    );
    assert_eq!(diagnostic.help.last().map(String::as_str), Some(CLASS_HINT));
}

#[test]
fn repeated_modifiers() {
    let source = "button data-on:click__once__once=(e) { }";
    let diagnostic = assert_one(source, "`__once` appears twice");
    assert_eq!(covered(source, &diagnostic), "click__once__once");
}

#[test]
fn case_needs_a_key() {
    let diagnostic = assert_one(
        "div data-signals__case.camel=(s) { }",
        "`__case` converts the key; `data-signals` has none here",
    );
    assert_eq!(
        diagnostic.help,
        ["add a key (`data-signals:my-key__case.camel`) or remove `__case`"]
    );
}

#[test]
fn uppercase_names() {
    let source = "div data-on:keyDown=(e) { }";
    let diagnostic = assert_one(
        source,
        "attribute names are lowercase in the browser (`data-on:keyDown` defines \
         `data-on:keydown`)",
    );
    // `on` converts keys to kebab-case by default and event names are case-sensitive:
    // the lowercase event, and `__case.camel` only for a custom camelCase event.
    assert_eq!(
        diagnostic.help,
        [
            "write `data-on:keydown`: DOM event names are case-sensitive and mostly lowercase",
            "for a custom camelCase event `keyDown`, write the key in kebab-case with \
             `__case.camel`: `data-on:key-down__case.camel`",
        ]
    );
    assert_eq!(covered(source, &diagnostic), "data-on:keyDown");

    // Camel is the default for `signals`, `bind`, `computed`, `indicator` and `ref`.
    let diagnostic = assert_one(
        "div data-signals:myKey__ifmissing=(e) { }",
        "attribute names are lowercase in the browser (`data-signals:myKey__ifmissing` \
         defines `data-signals:mykey__ifmissing`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write the key in kebab-case: `data-signals:my-key__ifmissing` (camelCase is the \
          default for `data-signals`, so it defines `myKey`)"
        ]
    );
    let diagnostic = assert_one(
        "input data-bind:userName;",
        "attribute names are lowercase in the browser (`data-bind:userName` defines \
         `data-bind:username`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write the key in kebab-case: `data-bind:user-name` (camelCase is the default for \
          `data-bind`, so it defines `userName`)"
        ]
    );
    let diagnostic = assert_one(
        "div data-signals:MyKey=(e) { }",
        "attribute names are lowercase in the browser (`data-signals:MyKey` defines \
         `data-signals:mykey`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write the key in kebab-case with `__case.pascal`: `data-signals:my-key__case.pascal` \
          (it defines `MyKey`)"
        ]
    );

    // `class` is kebab by default: `__case.camel`.
    let diagnostic = assert_one(
        "div data-class:isOpen=(e) { }",
        "attribute names are lowercase in the browser (`data-class:isOpen` defines \
         `data-class:isopen`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write the key in kebab-case with `__case.camel`: `data-class:is-open__case.camel` \
          (it defines `isOpen`)"
        ]
    );

    for (source, lower) in [
        ("p data-Show=(e) { }", "data-show"),
        ("p DATA-show=(e) { }", "data-show"),
        // `__case.kebab` uses the key as written: lower case is right.
        (
            "div data-class:isOpen__case.kebab=(e) { }",
            "data-class:isopen__case.kebab",
        ),
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].help,
            [format!("write `{lower}`")],
            "{source}"
        );
    }

    // `__case` already written (not `kebab`): the kebab key, modifiers as written.
    for (source, help) in [
        (
            "div data-signals:myKey__case.camel=(e) { }",
            "write the key in kebab-case: `data-signals:my-key__case.camel` (`__case.camel` \
             converts it)",
        ),
        (
            "div data-class:isOpen__case.camel=(e) { }",
            "write the key in kebab-case: `data-class:is-open__case.camel` (`__case.camel` \
             converts it)",
        ),
        (
            "div data-on:myEvent__once__case.camel=(e) { }",
            "write the key in kebab-case: `data-on:my-event__once__case.camel` \
             (`__case.camel` converts it)",
        ),
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert_eq!(diagnostics[0].help, [help], "{source}");
    }
}

#[test]
fn quoted_fragments() {
    let source = r#"button data-on:"click__debounce.500ms"=(e) { }"#;
    let diagnostic = assert_one(
        source,
        "write Datastar names unquoted: `data-on:click__debounce.500ms`",
    );
    assert_eq!(
        diagnostic.help,
        ["or quote the whole name for a non-Datastar attribute: \
             `\"data-on:click__debounce.500ms\"`"]
    );
    assert_eq!(
        covered(source, &diagnostic),
        source[7..].split('=').next().unwrap_or_default()
    );

    let diagnostic = assert_one(
        r#"html data-"theme"=(e) { }"#,
        "a Datastar name cannot have quoted parts",
    );
    assert_eq!(
        diagnostic.help,
        ["quote the whole name for a non-Datastar attribute: `\"data-theme\"`"]
    );

    // A joined name that would not lex unquoted (`1.5s` is one float) is not suggested.
    let diagnostic = assert_one(
        r#"button data-on:"click__throttle.1.5s"=(e) { }"#,
        "a Datastar name cannot have quoted parts",
    );
    assert_eq!(
        diagnostic.help,
        ["quote the whole name for a non-Datastar attribute: `\"data-on:click__throttle.1.5s\"`"]
    );
    for source in [
        r#"button data-on:"click__throttle.1e3"=(e) { }"#,
        r#"button data-on:"click.x"=(e) { }"#,
    ] {
        assert_one(source, "a Datastar name cannot have quoted parts");
    }
    assert_one(
        r#"button data-on:"click__throttle.1s.noleading__once"=(e) { }"#,
        "write Datastar names unquoted: `data-on:click__throttle.1s.noleading__once`",
    );
}

#[test]
fn string_literal_values() {
    let source = r#"p data-show="$open" { }"#;
    let diagnostic = assert_one(
        source,
        "Datastar values are typed: `data-show` takes `js!{ .. }`, not a string literal",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write the value with `js!`: `data-show=js!{ .. }`, \
             or splice a `Js` value built with `js!`",
            "for a non-Datastar attribute, quote the name: `\"data-show\"=..`",
        ]
    );
    assert_eq!(covered(source, &diagnostic), r#""$open""#);

    assert_one(
        r#"input data-bind="title";"#,
        "Datastar values are typed: `data-bind` takes `SignalName`, not a string literal",
    );
    assert_one(
        r#"div data-signals="{}" { }"#,
        "Datastar values are typed: `data-signals` takes `Signals`, not a string literal",
    );
    assert_one(
        r#"div data-signals:open="true" { }"#,
        "Datastar values are typed: `data-signals` takes `js!{ .. }`, not a string literal",
    );
    assert_one(
        r#"html data-nonce="abc" { }"#,
        "`data-nonce` takes the request's nonce, not a string literal",
    );
}

#[test]
fn markup_values() {
    assert_one(
        r#"p data-show={ "a" (b) } { }"#,
        "`data-show` takes `js!{ .. }`, a spliced value `(expr)` or `[option]`",
    );
    assert_one(
        r#"p data-show=@if a { "x" } { }"#,
        "`data-show` takes `js!{ .. }`, a spliced value `(expr)` or `[option]`",
    );
}

#[test]
fn missing_values() {
    let source = "p data-show { }";
    let diagnostic = assert_one(source, "`data-show` needs a value: `data-show=js!{ .. }`");
    assert_eq!(covered(source, &diagnostic), "data-show");
    assert_eq!(diagnostic.help, ["write `data-show=js!{ .. }`"]);
    let diagnostic = assert_one(
        "button data-on:click { }",
        "`data-on` needs a value: `data-on:click=js!{ .. }`",
    );
    assert_eq!(diagnostic.help, ["write `data-on:click=js!{ .. }`"]);
    let diagnostic = assert_one(
        "input data-bind;",
        "`data-bind` needs a key or a value: `data-bind:title` or `data-bind=$name`",
    );
    assert_eq!(
        diagnostic.help,
        ["write `data-bind:title` or `data-bind=$name`"]
    );
}

#[test]
fn denied_values() {
    let source = "div data-ignore=(x) { }";
    let diagnostic = assert_one(source, "`data-ignore` takes no value");
    assert_eq!(covered(source, &diagnostic), "data-ignore=(x)");
    assert_one(
        "input data-bind:title=(n);",
        "`data-bind` takes a key or a value, not both: `data-bind:title` or `data-bind=$name`",
    );
}

#[test]
fn id_reference_values_keep_their_error() {
    // A single id and a list in parentheses alike, also where the value is denied.
    for source in [
        "p data-show=#x { }",
        "p data-show=(#x #y) { }",
        "p data-ignore=(#x #y) { }",
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert!(
            diagnostics[0].message.starts_with(
                "id references (`#name`, `(#a #b)`) are only for id-reference attributes"
            ),
            "{diagnostics:?}"
        );
        assert!(
            diagnostics[0].help[0].starts_with("Datastar values are"),
            "{diagnostics:?}"
        );
    }
}

#[test]
fn several_errors_in_one_attribute() {
    // A key rule, a modifier and a value, each reported.
    let diagnostics = checked(r#"p data-show:x__once="y" { }"#, &DATASTAR);
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "`data-show` takes no key",
            "`data-show` takes no modifiers",
            "Datastar values are typed: `data-show` takes `js!{ .. }`, not a string literal",
        ]
    );
}

#[test]
fn an_empty_key_is_an_error() {
    // The bundle splits with `/:(.+)/`, which does not match `signals:`: the plugin
    // becomes `signals:` and Datastar ignores the attribute.
    for (source, without) in [
        (
            "div data-signals:__ifmissing=(s) { }",
            "data-signals__ifmissing",
        ),
        (
            "div data-on-intersect:__once=(e) { }",
            "data-on-intersect__once",
        ),
        ("div data-init:__delay.1s=(e) { }", "data-init__delay.1s"),
        ("input data-bind:__prop.value=(n);", "data-bind__prop.value"),
        ("div data-ignore:__self { }", "data-ignore__self"),
    ] {
        let diagnostic = assert_one(source, "empty key after `:`");
        assert_eq!(
            diagnostic.help,
            [format!("write a key or drop the `:`: `{without}`")],
            "{source}"
        );
        assert_eq!(covered(source, &diagnostic), ":", "{source}");
    }
    // `data-on` needs a key: no concrete name.
    let diagnostic = assert_one("button data-on:__once=(e) { }", "empty key after `:`");
    assert_eq!(diagnostic.help, ["write a key or drop the `:`"]);
}

#[test]
fn key_and_value_echo_the_written_key() {
    let diagnostic = assert_one(
        "input data-bind:email=(n);",
        "`data-bind` takes a key or a value, not both: `data-bind:email` or `data-bind=$name`",
    );
    assert_eq!(
        diagnostic.help,
        ["the key form names the signal in the attribute name: `data-bind:email`"]
    );
}

#[test]
fn conversions_follow_the_bundle() {
    // Only a `-` before a lowercase letter is converted (`/-[a-z]/`).
    let diagnostic = assert_one(
        "div data-signals:my-2Key=(e) { }",
        "attribute names are lowercase in the browser (`data-signals:my-2Key` defines \
         `data-signals:my-2key`)",
    );
    assert_eq!(
        diagnostic.help,
        [
            "write the key in kebab-case: `data-signals:my-2-key` (camelCase is the default for \
          `data-signals`, so it defines `my-2Key`)"
        ]
    );
    // An all-caps key on `data-on`: no custom-event help.
    let diagnostic = assert_one(
        "div DATA-ON:CLICK=(e) { }",
        "attribute names are lowercase in the browser (`DATA-ON:CLICK` defines \
         `data-on:click`)",
    );
    assert_eq!(
        diagnostic.help,
        ["write `data-on:click`: DOM event names are case-sensitive and mostly lowercase"]
    );
}

#[test]
fn a_time_modifier_typo_without_tags_suggests_a_time() {
    let diagnostic = assert_one(
        "button data-on:click__debounse=(e) { }",
        "`__debounse` is not a modifier of `data-on`",
    );
    assert_eq!(diagnostic.help[0], "did you mean `__debounce.300ms`?");
    // With tags, or when the name would still be invalid: the modifier only.
    let diagnostic = assert_one(
        "button data-on:click__debounse.500ms=(e) { }",
        "`__debounse` is not a modifier of `data-on`",
    );
    assert_eq!(diagnostic.help[0], "did you mean `__debounce`?");
    let diagnostics = checked("button data-on:click__delai__bogus=(e) { }", &DATASTAR);
    assert_eq!(
        diagnostics[0].help[0], "did you mean `__delay`?",
        "{diagnostics:?}"
    );
}

/// The help on an error at the last tag of a modifier.
const CLASS_HINT: &str = "classes come before attributes, so a `.` after a modifier is one of \
                          its tags; write a class before the attribute";

#[test]
fn errors_on_a_last_tag_mention_a_class_after_the_attribute() {
    for (source, message) in [
        (
            "div data-on:click__debounce.300ms.leading .card=(e) { }",
            "`card` is not a tag of `__debounce`",
        ),
        (
            "input data-bind__prop.value .x=(n);",
            "`__prop` takes exactly one name",
        ),
        (
            "div data-signals:k__case.camel .x=(e) { }",
            "`__case` takes exactly one tag",
        ),
        (
            "div data-on-intersect__threshold.25 .x=(e) { }",
            "`__threshold` takes a number from 0 to 100",
        ),
    ] {
        let diagnostic = assert_one(source, message);
        assert_eq!(
            diagnostic.help.last().map(String::as_str),
            Some(CLASS_HINT),
            "{source}"
        );
    }
    // `__event` takes a list: a class after it is silently an event name.
    assert_ok("input data-bind__event.change .x=(n);");
}

#[test]
fn signal_keys_take_paths() {
    for source in [
        "input data-bind:form.title;",
        "div data-indicator:form.busy { }",
        "div data-ref:a.b { }",
        "div data-signals:form.title=(e) { }",
        "div data-computed:form.total=(e) { }",
        "div data-signals:form.my-key__case.camel=(e) { }",
    ] {
        assert_ok(source);
    }
    // Quoted, it is a valid name to suggest.
    assert_one(
        r#"div data-signals:"a.b"=(e) { }"#,
        "write Datastar names unquoted: `data-signals:a.b`",
    );
}

#[test]
fn other_keys_cannot_contain_a_dot() {
    let source = "button data-on:click.x=(e) { }";
    let diagnostic = assert_one(source, "`data-on` keys cannot contain `.`: `click.x`");
    assert_eq!(
        diagnostic.help,
        [
            "write `data-on:click`",
            "classes come before attributes, so a `.` after a key continues the key; write a \
             class before the attribute",
        ]
    );
    assert_eq!(covered(source, &diagnostic), ".x");
    for (source, message) in [
        (
            "div data-style:display.card=(e) { }",
            "`data-style` keys cannot contain `.`: `display.card`",
        ),
        (
            "div data-attr:title.x=(e) { }",
            "`data-attr` keys cannot contain `.`: `title.x`",
        ),
        (
            "div data-class:hidden.x=(e) { }",
            "`data-class` keys cannot contain `.`: `hidden.x`",
        ),
        // After a modifier the `.` starts a tag, not part of the key.
        (
            "button data-on:click__once .card=(e) { }",
            "`__once` takes no tags",
        ),
    ] {
        assert_one(source, message);
    }
}

#[test]
fn partly_quoted_names_are_checked() {
    assert_one(
        r#"button "data"-on:click=(e) { }"#,
        "write Datastar names unquoted: `data-on:click`",
    );
    assert_one(
        r#"button "data-on":click=(e) { }"#,
        "write Datastar names unquoted: `data-on:click`",
    );
    // One quoted literal stays the escape hatch.
    assert_ok(r#"button "data-on:click"=(e) { }"#);
}

#[test]
fn a_key_cannot_start_with_a_colon() {
    let diagnostic = assert_one(
        "button data-on::click=(e) { }",
        "a key cannot start with `:`",
    );
    assert_eq!(diagnostic.help, ["write one `:`: `data-on:click`"]);
}

#[test]
fn denied_value_help_keeps_the_modifiers() {
    let diagnostic = assert_one(
        "div data-ignore__self=(x) { }",
        "`data-ignore` takes no value",
    );
    assert_eq!(
        diagnostic.help,
        ["write `data-ignore__self` alone, or `data-ignore__self[condition]` to toggle it"]
    );
}

#[test]
fn signals_need_a_value() {
    // The table overrides the bundle (no requirement): without a value, a keyed
    // `data-signals:open` deletes the signal and a bare `data-signals` does nothing.
    let diagnostic = assert_one(
        "div data-signals { }",
        "`data-signals` needs a value: `data-signals=(signals)`",
    );
    assert_eq!(diagnostic.help, ["write `data-signals=(signals)`"]);
    let diagnostic = assert_one(
        "div data-signals:open { }",
        "`data-signals` needs a value: `data-signals:open=js!{ .. }`",
    );
    assert_eq!(diagnostic.help, ["write `data-signals:open=js!{ .. }`"]);
    assert_one(
        "div data-signals:open__ifmissing { }",
        "`data-signals` needs a value: `data-signals:open__ifmissing=js!{ .. }`",
    );
    // `data-json-signals` takes no key: alone it is fine.
    assert_ok("pre data-json-signals { }");
}

#[test]
fn data_attr_keys_that_animate_a_url_are_errors() {
    for source in [
        r#"animate attributeName="opacity" data-attr:values=(x) data-attr:to=(x) { }"#,
        r#"animate attributeName="opacity" data-attr:by=(x) { }"#,
        r#"animateTransform attributeName="transform" data-attr:by=(x) data-attr:to=(x) { }"#,
        "animate data-attr:values=(x) { }",
        r#"animate attributeName="href" values="/a;/b" data-attr:dur=(x) { }"#,
        r#"animate attributeName="href" "data-attr:values"=(x) data-attr=(y) { }"#,
        r#"animateTransform attributeName="href" "data-attr:by"=(x) by="/a" { }"#,
        r#"animateMotion attributeName="href" data-attr:by=(x) { }"#,
        r#"set data-attr:attributename=(x) to="/b" { }"#,
    ] {
        assert_ok(source);
    }
    for element in ["animate", "animateTransform", "set"] {
        for key in ["values", "to", "from", "by"] {
            let diagnostic = assert_one(
                &format!(r#"{element} attributeName="href" data-attr:{key}=(x) {{ }}"#),
                &format!(
                    "`data-attr:{key}` would animate `href` to an unchecked URL: with \
                     `attributeName=\"href\"`, no client-side expression can set it"
                ),
            );
            assert_eq!(
                diagnostic.help[1],
                format!(
                    "a value you trust: quote the name, `\"data-attr:{key}\"=(..)` (unchecked)"
                )
            );
            for (target, reason) in [
                ("attributeName=(y)", "`attributeName` is not a literal"),
                (
                    r#"attributeName="opacity" data-attr:attributename=(y)"#,
                    "`data-attr:attributename` chooses the attribute in the browser",
                ),
            ] {
                assert_one(
                    &format!("{element} {target} data-attr:{key}=(x) {{ }}"),
                    &format!(
                        "`data-attr:{key}` could animate a URL attribute to an unchecked URL: \
                         {reason}"
                    ),
                );
            }
        }
    }
    // A client-side `attributeName` leaves the target unknown for splices too.
    let diagnostics = checked("set data-attr:attributename=(x) to=(y) { }", &DATASTAR);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    // Whitespace around the literal name does not hide it.
    assert_one(
        r#"set attributeName=" href " data-attr:to=(y) { }"#,
        "`data-attr:to` would animate `href` to an unchecked URL: with \
         `attributeName=\"href\"`, no client-side expression can set it",
    );
    // Upper case is one error, on the name.
    let diagnostics = checked(
        r#"set attributeName="href" data-attr:TO=(y) { }"#,
        &DATASTAR,
    );
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
}

#[test]
fn data_attr_keys_that_set_code_or_urls_are_errors() {
    assert_ok("a data-attr:hreflang=(x) data-attr:aria-label=(x) { }");
    assert_ok("a data-attr=(x) { }");
    assert_ok(r#"button "data-attr:onclick"=(x) { }"#);
    assert_ok(r#"a "data-attr:href"=(x) { }"#);
    assert_one(
        "button data-attr:onclick=(x) { }",
        "`data-attr:onclick` would set code from a client-side expression",
    );
    assert_one(
        "button data-attr:onpointerdown=(x) { }",
        "`data-attr:onpointerdown` would set code from a client-side expression",
    );
    assert_one(
        "iframe data-attr:srcdoc=(x) { }",
        "`data-attr:srcdoc` would set code from a client-side expression",
    );
    for key in URL_ATTRIBUTES {
        let diagnostic = assert_one(
            &format!("a data-attr:{key}=(x) {{ }}"),
            &format!("`data-attr:{key}` would set an unchecked URL from a client-side expression"),
        );
        assert_eq!(
            diagnostic.help,
            [
                format!("render the URL on the server, where its scheme is checked: `{key}=(url)`"),
                format!("a value you trust: quote the name, `\"data-attr:{key}\"=..` (unchecked)"),
            ],
        );
    }
    // The form of the value adds no second error.
    for value in ["", "=\"/x\"", "=[x]", "=$url", "=js!{ $url }"] {
        let source = format!("a data-attr:href{value} {{ }}");
        let messages: Vec<String> = checked(&source, &DATASTAR)
            .into_iter()
            .map(|diagnostic| diagnostic.message)
            .collect();
        assert_eq!(
            messages,
            ["`data-attr:href` would set an unchecked URL from a client-side expression"],
            "{source:?}"
        );
    }
    // No help suggests a name that is an error itself.
    for source in [
        "a data-attr:Href=(x) { }",
        "a data-Attr:href=(x) { }",
        "a data-atr:href=(x) { }",
        r#"a data-attr:"href"=(x) { }"#,
        "button data-Attr:onclick=(x) { }",
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source:?}: {diagnostics:?}");
        assert!(
            !diagnostics[0]
                .help
                .iter()
                .any(|help| help.contains("`data-attr:")),
            "{source:?}: {diagnostics:?}"
        );
    }
}

/// The help on a `js!` or signal value of another attribute compiles as written: it keeps
/// the quotes of the name, and an event handler takes no computed value.
#[test]
fn js_values_on_other_attributes() {
    for (attribute, message, help) in [
        (
            r#""data-bind__prop.href"=$url"#,
            r#"a signal is a value of Datastar attributes, not of `"data-bind__prop.href"`"#,
            r#"build the value in Rust: `"data-bind__prop.href"=(value)`"#,
        ),
        (
            r#""data-bind__prop.href"=js!{ $url }"#,
            r#"`js!{ .. }` is a value of Datastar attributes, not of `"data-bind__prop.href"`"#,
            r#"build the value in Rust: `"data-bind__prop.href"=(value)`"#,
        ),
        (
            "title=$url",
            "a signal is a value of Datastar attributes, not of `title`",
            "build the value in Rust: `title=(value)`",
        ),
        (
            "onclick=$url",
            "a signal is a value of Datastar attributes, not of `onclick`",
            "write `data-on:click=js!{ .. }`; code that does not fit `js!` goes in a JS action \
             file",
        ),
    ] {
        let diagnostics = checked(&format!("p {attribute} {{ }}"), &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{attribute}: {diagnostics:?}");
        assert_eq!(diagnostics[0].message, message);
        assert_eq!(diagnostics[0].help, [help]);
    }
    assert_ok(r#"p "data-bind__prop.href"=(value) { }"#);
    // Partly quoted: only the error of the quoted part.
    let diagnostics = checked(r#"p data-foo-"y"=js!{ $url } { }"#, &DATASTAR);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].message,
        "a Datastar name cannot have quoted parts"
    );
}

const HREF_HELP: &str = "write the URL as a literal, or set `href=(url)` on the animated \
                         element, where its scheme is checked (with `strict-values`, `href` \
                         takes only a literal or a typed route)";

/// On an animation element whose values take only literals, the help on a `js!` or signal
/// value is that of the animation rule, not the splice that the rule rejects.
#[test]
fn js_values_on_restricted_animation_values() {
    let url = [
        HREF_HELP,
        "a value you trust: quote the name, `\"values\"=(value)` (unchecked)",
    ];
    let unknown = "write `attributeName` as a literal, such as `attributeName=\"opacity\"`; use \
                   `@match` to choose between elements";
    for value in ["$url", "js!{ $url }"] {
        let source = format!(r#"animate attributeName="href" values={value} {{ }}"#);
        let diagnostics = checked(&source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert_eq!(diagnostics[0].help, url, "{source}");
    }
    for source in [
        "set attributeName=(name) values=$url { }",
        // A `js!` or signal `attributeName` is not a literal either: its own error suggests
        // a splice, after which the value may not be one.
        "set attributeName=$name values=$url { }",
        "set attributeName=js!{ $name } values=$url { }",
    ] {
        let diagnostics = checked(source, &DATASTAR);
        let help = &diagnostics.last().expect("an error").help;
        assert_eq!(help[0], unknown, "{source}: {diagnostics:?}");
    }
    // Such an `attributeName` restricts a splice too.
    let diagnostics = checked("set attributeName=$name values=(x) { }", &DATASTAR);
    assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    assert_eq!(diagnostics[1].help[0], unknown);
    // The rule ends with the element's attributes.
    for source in [
        r#"animate attributeName="opacity" values=$url { }"#,
        "animate values=$url { }",
        r#"animate attributeName="href" dur=$url { }"#,
        r#"animate attributeName="href" { p values=$url { } }"#,
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert!(
            diagnostics[0].help[0].starts_with("build the value in Rust"),
            "{source}: {diagnostics:?}"
        );
    }
}

/// A `data-attr:` key for an animated value has to go, so no help suggests a value for it.
#[test]
fn client_set_animation_values_have_one_error() {
    for value in ["=$url", "=js!{ $url }", "=\"a\"", "=#a", "=(x)", ""] {
        let source = format!(r#"animate attributeName="href" data-attr:values{value} {{ }}"#);
        let diagnostics = checked(&source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].help,
            [
                HREF_HELP.replace("as a literal", "as a literal in `values`"),
                "a value you trust: quote the name, `\"data-attr:values\"=(..)` (unchecked)"
                    .to_owned(),
            ],
            "{source}"
        );
    }
}

/// An id reference in an animated value gets no splice help where a splice is an error.
#[test]
fn id_references_on_restricted_animation_values() {
    for value in ["#a", "(#a #b)"] {
        let source = format!(r#"animate attributeName="href" to={value} {{ }}"#);
        let diagnostics = checked(&source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].help,
            [
                HREF_HELP,
                "a value you trust: quote the name, `\"to\"=(value)` (unchecked)"
            ],
            "{source}"
        );
    }
}

/// With a `data-attr:attributename` key, the help says to remove it, also next to a literal
/// `attributeName`.
#[test]
fn client_set_attribute_name_is_to_be_removed() {
    for source in [
        r#"set attributeName="opacity" data-attr:attributename=js!{ $a } to=(x) { }"#,
        "set attributeName=(name) data-attr:attributename=js!{ $a } to=(x) { }",
        "set data-attr:attributename=js!{ $a } attributeName=(name) to=(x) { }",
    ] {
        let diagnostics = checked(source, &DATASTAR);
        assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
        assert!(
            diagnostics[0].help[0].starts_with("remove `data-attr:attributename` and write"),
            "{source}: {diagnostics:?}"
        );
    }
    // A literal URL name decides, also after the key.
    let source = r#"set data-attr:attributename=js!{ $a } attributeName="href" to=(x) { }"#;
    let diagnostics = checked(source, &DATASTAR);
    assert_eq!(diagnostics[0].help[0], HREF_HELP, "{diagnostics:?}");
}
